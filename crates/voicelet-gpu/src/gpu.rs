use std::num::NonZeroU64;
use std::sync::mpsc;

use anyhow::{anyhow, bail, Result};
use bytemuck::Pod;

pub const PARAM_SLOT: usize = 256;
pub const PARAM_BIND_SIZE: u64 = 256;

pub struct Gpu {
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    pub info: wgpu::AdapterInfo,
    pub limits: wgpu::Limits,
}

impl Gpu {
    pub fn new_dx12() -> Result<Self> {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
            backends: wgpu::Backends::DX12,
            ..wgpu::InstanceDescriptor::new_without_display_handle()
        });
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            compatible_surface: None,
            ..Default::default()
        }))
        .map_err(|e| anyhow!("no DX12 adapter available: {e}"))?;
        let info = adapter.get_info();
        if info.backend != wgpu::Backend::Dx12 {
            bail!("adapter backend is {:?}, not Dx12", info.backend);
        }
        let limits = adapter.limits();
        let (device, queue) =
            pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
                label: Some("voicelet-gpu"),
                required_features: wgpu::Features::empty(),
                required_limits: limits.clone(),
                ..Default::default()
            }))?;
        Ok(Self {
            device,
            queue,
            info,
            limits,
        })
    }

    pub fn buffer(&self, label: &str, size: u64, extra: wgpu::BufferUsages) -> wgpu::Buffer {
        self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some(label),
            size,
            usage: wgpu::BufferUsages::STORAGE
                | wgpu::BufferUsages::COPY_DST
                | wgpu::BufferUsages::COPY_SRC
                | extra,
            mapped_at_creation: false,
        })
    }

    pub fn buffer_with_init(
        &self,
        label: &str,
        bytes: &[u8],
        extra: wgpu::BufferUsages,
    ) -> wgpu::Buffer {
        use wgpu::util::DeviceExt;
        self.device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some(label),
                contents: bytes,
                usage: wgpu::BufferUsages::STORAGE
                    | wgpu::BufferUsages::COPY_DST
                    | wgpu::BufferUsages::COPY_SRC
                    | extra,
            })
    }

    pub fn uniform_arena(&self, size: u64) -> wgpu::Buffer {
        self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("params-arena"),
            size,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        })
    }

    pub fn shader(&self, label: &str, src: &str) -> wgpu::ShaderModule {
        self.device
            .create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some(label),
                source: wgpu::ShaderSource::Wgsl(src.into()),
            })
    }

    pub fn kernel(
        &self,
        module: &wgpu::ShaderModule,
        entry: &str,
        specs: &[BindSpec],
    ) -> Result<Kernel> {
        let mut entries = Vec::with_capacity(specs.len());
        for (i, spec) in specs.iter().enumerate() {
            let binding = i as u32;
            let entry = match *spec {
                BindSpec::Storage { read_only } => wgpu::BindGroupLayoutEntry {
                    binding,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Storage { read_only },
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                BindSpec::UniformDynamic { min_size } => wgpu::BindGroupLayoutEntry {
                    binding,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: true,
                        min_binding_size: NonZeroU64::new(min_size as u64),
                    },
                    count: None,
                },
            };
            entries.push(entry);
        }
        let layout = self
            .device
            .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some(&format!("{entry}-bgl")),
                entries: &entries,
            });
        let pipeline_layout = self
            .device
            .create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some(&format!("{entry}-pl")),
                bind_group_layouts: &[Some(&layout)],
                immediate_size: 0,
            });
        let pipeline = self
            .device
            .create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: Some(&format!("{entry}-pipe")),
                layout: Some(&pipeline_layout),
                module,
                entry_point: Some(entry),
                compilation_options: Default::default(),
                cache: None,
            });
        Ok(Kernel { pipeline, layout })
    }

    pub fn make_bind_group(
        &self,
        label: &str,
        kernel: &Kernel,
        res: &[Res<'_>],
    ) -> wgpu::BindGroup {
        let entries: Vec<wgpu::BindGroupEntry<'_>> = res
            .iter()
            .enumerate()
            .map(|(i, r)| {
                let resource = match r {
                    Res::Buf(b) => b.as_entire_binding(),
                    Res::Uniform(b, size) => wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                        buffer: b,
                        offset: 0,
                        size: NonZeroU64::new(*size),
                    }),
                };
                wgpu::BindGroupEntry {
                    binding: i as u32,
                    resource,
                }
            })
            .collect();
        self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some(label),
            layout: &kernel.layout,
            entries: &entries,
        })
    }

    pub fn dispatch(
        &self,
        enc: &mut wgpu::CommandEncoder,
        label: &str,
        kernel: &Kernel,
        bg: &wgpu::BindGroup,
        params_offset: u32,
        groups: (u32, u32, u32),
    ) {
        let mut pass = enc.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some(label),
            timestamp_writes: None,
        });
        pass.set_pipeline(&kernel.pipeline);
        pass.set_bind_group(0, bg, &[params_offset]);
        pass.dispatch_workgroups(groups.0, groups.1, groups.2);
    }

    pub fn wait(&self) {
        self.device
            .poll(wgpu::PollType::wait_indefinitely())
            .expect("device poll");
    }

    pub fn submit(&self, enc: wgpu::CommandEncoder) {
        self.queue.submit([enc.finish()]);
    }

    pub fn submit_and_wait(&self, enc: wgpu::CommandEncoder) {
        self.queue.submit([enc.finish()]);
        self.wait();
    }

    pub fn read_f32(
        &self,
        src: &wgpu::Buffer,
        offset_bytes: u64,
        count: usize,
    ) -> Result<Vec<f32>> {
        let size = (count * 4) as u64;
        let staging = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("readback"),
            size,
            usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let mut enc = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("readback"),
            });
        enc.copy_buffer_to_buffer(src, offset_bytes, &staging, 0, size);
        self.queue.submit([enc.finish()]);
        self.wait();
        let (tx, rx) = mpsc::channel();
        staging.slice(..).map_async(wgpu::MapMode::Read, move |r| {
            let _ = tx.send(r);
        });
        self.wait();
        rx.recv().map_err(|e| anyhow!("map channel: {e}"))??;
        let data = staging.slice(..).get_mapped_range()?;
        let out: Vec<f32> = bytemuck::cast_slice(&data).to_vec();
        drop(data);
        staging.unmap();
        Ok(out)
    }

    pub fn map_read_f32(&self, staging: &wgpu::Buffer, count: usize) -> Result<Vec<f32>> {
        let (tx, rx) = mpsc::channel();
        staging
            .slice(..(count * 4) as u64)
            .map_async(wgpu::MapMode::Read, move |r| {
                let _ = tx.send(r);
            });
        self.wait();
        rx.recv().map_err(|e| anyhow!("map channel: {e}"))??;
        let data = staging.slice(..).get_mapped_range()?;
        let out: Vec<f32> = bytemuck::cast_slice(&data).to_vec();
        drop(data);
        staging.unmap();
        Ok(out)
    }

    pub fn read_bytes(&self, src: &wgpu::Buffer, offset_bytes: u64, size: u64) -> Result<Vec<u8>> {
        let staging = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("readback-bytes"),
            size,
            usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let mut enc = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("readback-bytes"),
            });
        enc.copy_buffer_to_buffer(src, offset_bytes, &staging, 0, size);
        self.queue.submit([enc.finish()]);
        self.wait();
        let (tx, rx) = mpsc::channel();
        staging.slice(..).map_async(wgpu::MapMode::Read, move |r| {
            let _ = tx.send(r);
        });
        self.wait();
        rx.recv().map_err(|e| anyhow!("map channel: {e}"))??;
        let data = staging.slice(..).get_mapped_range()?;
        let out = data.to_vec();
        drop(data);
        staging.unmap();
        Ok(out)
    }

    pub fn read_u32(
        &self,
        src: &wgpu::Buffer,
        offset_bytes: u64,
        count: usize,
    ) -> Result<Vec<u32>> {
        let v = self.read_f32(src, offset_bytes, count)?;
        Ok(v.into_iter().map(|f| f.to_bits()).collect())
    }
}

#[derive(Clone, Copy)]
pub enum BindSpec {
    Storage { read_only: bool },
    UniformDynamic { min_size: usize },
}

pub enum Res<'a> {
    Buf(&'a wgpu::Buffer),
    Uniform(&'a wgpu::Buffer, u64),
}

pub struct Kernel {
    pub pipeline: wgpu::ComputePipeline,
    pub layout: wgpu::BindGroupLayout,
}

pub struct ParamsArena {
    pub bytes: Vec<u8>,
    cap: usize,
}

impl ParamsArena {
    pub fn new(cap: usize) -> Self {
        Self {
            bytes: Vec::with_capacity(cap),
            cap,
        }
    }

    pub fn reset(&mut self) {
        self.bytes.clear();
    }

    pub fn push<T: Pod>(&mut self, value: &T) -> Result<u32> {
        let off = self.bytes.len();
        if off + PARAM_SLOT > self.cap {
            bail!("params arena exhausted at {off}");
        }
        // arena is always 256-aligned before push
        debug_assert_eq!(off % PARAM_SLOT, 0);
        self.bytes.extend_from_slice(bytemuck::bytes_of(value));
        self.bytes.resize(off + PARAM_SLOT, 0);
        Ok(off as u32)
    }

    pub fn upload(&self, gpu: &Gpu, buf: &wgpu::Buffer) {
        if !self.bytes.is_empty() {
            gpu.queue.write_buffer(buf, 0, &self.bytes);
        }
    }
}

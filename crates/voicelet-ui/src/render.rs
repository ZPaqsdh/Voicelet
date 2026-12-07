//! B2 渲染：D3D11 -> DXGI 合成交换链 -> D2D/DWrite，DirectComposition 以像素 alpha 合成。
//! 内容：中文文本、单/多行输入框、选区、光标、IME 组合串下划线；所有坐标用 DIP。

use anyhow::anyhow;
use windows::core::{w, IUnknown, Interface, BOOL};
use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Direct2D::Common::{
    D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_COLOR_F, D2D1_PIXEL_FORMAT, D2D_RECT_F,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1CreateFactory, ID2D1Bitmap1, ID2D1DeviceContext, ID2D1Factory1, ID2D1Image,
    ID2D1RenderTarget, ID2D1SolidColorBrush, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
    D2D1_BITMAP_OPTIONS, D2D1_BITMAP_PROPERTIES1, D2D1_DEVICE_CONTEXT_OPTIONS_NONE,
    D2D1_DRAW_TEXT_OPTIONS_NONE, D2D1_FACTORY_TYPE_SINGLE_THREADED, D2D1_INTERPOLATION_MODE_LINEAR,
    D2D1_ROUNDED_RECT, D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE,
};
use windows::Win32::Graphics::Direct3D::D3D_DRIVER_TYPE_HARDWARE;
use windows::Win32::Graphics::Direct3D11::{
    D3D11CreateDevice, ID3D11Device, ID3D11DeviceContext, D3D11_CREATE_DEVICE_BGRA_SUPPORT,
    D3D11_SDK_VERSION,
};
use windows::Win32::Graphics::DirectComposition::{
    DCompositionCreateDevice, IDCompositionDevice, IDCompositionTarget, IDCompositionVisual,
};
use windows::Win32::Graphics::DirectWrite::{
    DWriteCreateFactory, IDWriteFactory, IDWriteTextFormat, IDWriteTextLayout,
    DWRITE_FACTORY_TYPE_SHARED, DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL,
    DWRITE_FONT_WEIGHT_NORMAL, DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_HIT_TEST_METRICS,
    DWRITE_LINE_SPACING_METHOD_UNIFORM, DWRITE_MEASURING_MODE_NATURAL,
    DWRITE_PARAGRAPH_ALIGNMENT_CENTER, DWRITE_PARAGRAPH_ALIGNMENT_NEAR,
    DWRITE_TEXT_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_LEADING, DWRITE_TEXT_METRICS,
    DWRITE_TEXT_RANGE, DWRITE_WORD_WRAPPING_NO_WRAP, DWRITE_WORD_WRAPPING_WRAP,
};
use windows::Win32::Graphics::Dxgi::Common::{
    DXGI_ALPHA_MODE_PREMULTIPLIED, DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_FORMAT_UNKNOWN,
    DXGI_SAMPLE_DESC,
};
use windows::Win32::Graphics::Dxgi::{
    IDXGIDevice, IDXGIFactory2, IDXGISurface, IDXGISwapChain1, DXGI_PRESENT, DXGI_SCALING_STRETCH,
    DXGI_SWAP_CHAIN_DESC1, DXGI_SWAP_CHAIN_FLAG, DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL,
    DXGI_USAGE_RENDER_TARGET_OUTPUT,
};
use windows::Win32::Graphics::Imaging::{
    CLSID_WICImagingFactory, GUID_WICPixelFormat32bppPBGRA, IWICImagingFactory,
    WICBitmapDitherTypeNone, WICBitmapPaletteTypeCustom, WICDecodeMetadataCacheOnLoad,
};
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER};
use windows_numerics::Vector2;

use super::text::{Focus, TextEditor};
use super::theme;

const LINE_H: f32 = 24.0;
const FONT_FAMILY: windows::core::PCWSTR = w!("Microsoft YaHei UI");
const UI_FONT_FAMILY: windows::core::PCWSTR = w!("Segoe UI");

#[allow(dead_code)] // 部分字体字段供 experiments/voicelet-native 使用，主 workspace 不编译它
pub struct Renderer {
    _d3d_device: ID3D11Device,
    _d3d_context: ID3D11DeviceContext,
    _swap: IDXGISwapChain1,
    _dcomp: IDCompositionDevice,
    _comp_target: IDCompositionTarget,
    _visual: IDCompositionVisual,
    d2d_context: ID2D1DeviceContext,
    pub(super) rt: ID2D1RenderTarget,
    dwrite: IDWriteFactory,
    _bitmap: Option<ID2D1Bitmap1>,
    logo: Option<ID2D1Bitmap1>,
    pub(super) brush: ID2D1SolidColorBrush,
    pub(super) title_fmt: IDWriteTextFormat,
    pub(super) h1_fmt: IDWriteTextFormat,
    pub(super) h2_fmt: IDWriteTextFormat,
    pub(super) big_fmt: IDWriteTextFormat,
    pub(super) body_fmt: IDWriteTextFormat,
    pub(super) label_fmt: IDWriteTextFormat,
    editor_fmt: IDWriteTextFormat,
    pub(super) status_fmt: IDWriteTextFormat,
    pub(super) caption_fmt: IDWriteTextFormat,
    pub(super) center_fmt: IDWriteTextFormat,
    pub(super) center_small_fmt: IDWriteTextFormat,
    pub(super) set_h2: IDWriteTextFormat,
    pub(super) set_sub: IDWriteTextFormat,
    pub(super) set_h3: IDWriteTextFormat,
    pub(super) set_body: IDWriteTextFormat,
    pub(super) set_body_c: IDWriteTextFormat,
    pub(super) set_small: IDWriteTextFormat,
    pub(super) set_tag: IDWriteTextFormat,
    pub(super) set_btn: IDWriteTextFormat,
    pub(super) set_btn_c: IDWriteTextFormat,
    pub(super) set_pill: IDWriteTextFormat,
    pub(super) set_pill_c: IDWriteTextFormat,
    pub(super) set_name: IDWriteTextFormat,
    pub(super) set_mono: IDWriteTextFormat,
    pub(super) set_seg_c: IDWriteTextFormat,
    pub(super) set_seg_b: IDWriteTextFormat,
    pub(super) set_mono_c: IDWriteTextFormat,
    pub(super) width: u32,
    pub(super) height: u32,
    pub(super) dpi: f32,
    pub(super) full_bleed: bool,
    pub(super) settings_style: bool,
    caret_client: Option<(f32, f32, f32)>,
}

impl Renderer {
    pub fn new(hwnd: HWND, width: u32, height: u32, dpi: f32) -> anyhow::Result<Self> {
        unsafe {
            let mut device = None;
            let mut context = None;
            D3D11CreateDevice(
                None,
                D3D_DRIVER_TYPE_HARDWARE,
                Default::default(),
                D3D11_CREATE_DEVICE_BGRA_SUPPORT,
                None,
                D3D11_SDK_VERSION,
                Some(&mut device),
                None,
                Some(&mut context),
            )?;
            let d3d_device =
                device.ok_or_else(|| anyhow!("D3D11 device creation returned null"))?;
            let d3d_context =
                context.ok_or_else(|| anyhow!("D3D11 context creation returned null"))?;

            let dxgi_device: IDXGIDevice = d3d_device.cast()?;
            let adapter = dxgi_device.GetAdapter()?;
            let dxgi_factory: IDXGIFactory2 = adapter.GetParent()?;

            let desc = DXGI_SWAP_CHAIN_DESC1 {
                Width: width,
                Height: height,
                Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                Stereo: false.into(),
                SampleDesc: DXGI_SAMPLE_DESC {
                    Count: 1,
                    Quality: 0,
                },
                BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
                BufferCount: 2,
                Scaling: DXGI_SCALING_STRETCH,
                SwapEffect: DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL,
                AlphaMode: DXGI_ALPHA_MODE_PREMULTIPLIED,
                Flags: 0,
            };
            let device_unknown: IUnknown = d3d_device.cast()?;
            let swap = dxgi_factory.CreateSwapChainForComposition(&device_unknown, &desc, None)?;

            let dcomp: IDCompositionDevice = DCompositionCreateDevice(&dxgi_device)?;
            let comp_target = dcomp.CreateTargetForHwnd(hwnd, true)?;
            let visual = dcomp.CreateVisual()?;
            let content: IUnknown = swap.cast()?;
            visual.SetContent(&content)?;
            comp_target.SetRoot(&visual)?;
            dcomp.Commit()?;

            let d2d_factory: ID2D1Factory1 =
                D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
            let d2d_device = d2d_factory.CreateDevice(&dxgi_device)?;
            let d2d_context = d2d_device.CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE)?;
            let rt: ID2D1RenderTarget = d2d_context.cast()?;
            rt.SetAntialiasMode(D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
            rt.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);

            let dwrite: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
            let title_fmt = make_fmt(&dwrite, 15.0, DWRITE_FONT_WEIGHT_NORMAL)?;
            title_fmt.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
            let h1_fmt = make_fmt(&dwrite, 24.0, DWRITE_FONT_WEIGHT_SEMI_BOLD)?;
            let h2_fmt = make_fmt(&dwrite, 18.0, DWRITE_FONT_WEIGHT_SEMI_BOLD)?;
            let big_fmt = make_fmt(&dwrite, 34.0, DWRITE_FONT_WEIGHT_SEMI_BOLD)?;
            let body_fmt = make_fmt(&dwrite, 14.0, DWRITE_FONT_WEIGHT_NORMAL)?;
            let label_fmt = make_fmt(&dwrite, 13.0, DWRITE_FONT_WEIGHT_SEMI_BOLD)?;
            let editor_fmt = make_fmt(&dwrite, 15.0, DWRITE_FONT_WEIGHT_NORMAL)?;
            let status_fmt = make_fmt(&dwrite, 12.0, DWRITE_FONT_WEIGHT_NORMAL)?;
            let caption_fmt = make_fmt(&dwrite, 11.0, DWRITE_FONT_WEIGHT_NORMAL)?;
            let center_fmt = make_fmt(&dwrite, 13.0, DWRITE_FONT_WEIGHT_SEMI_BOLD)?;
            center_fmt.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_CENTER)?;
            center_fmt.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
            let center_small_fmt = make_fmt(&dwrite, 11.0, DWRITE_FONT_WEIGHT_NORMAL)?;
            center_small_fmt.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_CENTER)?;
            center_small_fmt.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
            let set_h2 =
                make_fmt_family(&dwrite, UI_FONT_FAMILY, 16.0, DWRITE_FONT_WEIGHT_SEMI_BOLD)?;
            let set_sub =
                make_fmt_family(&dwrite, UI_FONT_FAMILY, 12.5, DWRITE_FONT_WEIGHT_NORMAL)?;
            let set_h3 =
                make_fmt_family(&dwrite, UI_FONT_FAMILY, 13.5, DWRITE_FONT_WEIGHT_SEMI_BOLD)?;
            let set_body =
                make_fmt_family(&dwrite, UI_FONT_FAMILY, 13.0, DWRITE_FONT_WEIGHT_NORMAL)?;
            let set_body_c =
                make_fmt_family(&dwrite, UI_FONT_FAMILY, 13.0, DWRITE_FONT_WEIGHT_NORMAL)?;
            set_body_c.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
            let set_small =
                make_fmt_family(&dwrite, UI_FONT_FAMILY, 12.0, DWRITE_FONT_WEIGHT_NORMAL)?;
            let set_tag =
                make_fmt_family(&dwrite, UI_FONT_FAMILY, 11.0, DWRITE_FONT_WEIGHT_NORMAL)?;
            let set_btn =
                make_fmt_family(&dwrite, UI_FONT_FAMILY, 13.0, DWRITE_FONT_WEIGHT_NORMAL)?;
            let set_btn_c =
                make_fmt_family(&dwrite, UI_FONT_FAMILY, 13.0, DWRITE_FONT_WEIGHT_NORMAL)?;
            set_btn_c.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_CENTER)?;
            set_btn_c.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
            let set_pill =
                make_fmt_family(&dwrite, UI_FONT_FAMILY, 12.0, DWRITE_FONT_WEIGHT_NORMAL)?;
            let set_pill_c =
                make_fmt_family(&dwrite, UI_FONT_FAMILY, 12.0, DWRITE_FONT_WEIGHT_NORMAL)?;
            set_pill_c.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_CENTER)?;
            set_pill_c.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
            let set_name =
                make_fmt_family(&dwrite, UI_FONT_FAMILY, 14.0, DWRITE_FONT_WEIGHT_SEMI_BOLD)?;
            let set_mono =
                make_fmt_family(&dwrite, w!("Consolas"), 12.5, DWRITE_FONT_WEIGHT_SEMI_BOLD)?;
            let set_seg_c =
                make_fmt_family(&dwrite, UI_FONT_FAMILY, 12.5, DWRITE_FONT_WEIGHT_NORMAL)?;
            set_seg_c.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_CENTER)?;
            set_seg_c.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
            let set_seg_b =
                make_fmt_family(&dwrite, UI_FONT_FAMILY, 12.5, DWRITE_FONT_WEIGHT_SEMI_BOLD)?;
            set_seg_b.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_CENTER)?;
            set_seg_b.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
            let set_mono_c =
                make_fmt_family(&dwrite, w!("Consolas"), 12.5, DWRITE_FONT_WEIGHT_SEMI_BOLD)?;
            set_mono_c.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_CENTER)?;
            set_mono_c.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;

            let brush_color = D2D1_COLOR_F {
                r: 0.0,
                g: 0.0,
                b: 0.0,
                a: 1.0,
            };
            let brush = rt.CreateSolidColorBrush(&brush_color, None)?;

            Ok(Self {
                _d3d_device: d3d_device,
                _d3d_context: d3d_context,
                _swap: swap,
                _dcomp: dcomp,
                _comp_target: comp_target,
                _visual: visual,
                d2d_context,
                rt,
                dwrite,
                _bitmap: None,
                logo: None,
                brush,
                title_fmt,
                h1_fmt,
                h2_fmt,
                big_fmt,
                body_fmt,
                label_fmt,
                editor_fmt,
                status_fmt,
                caption_fmt,
                center_fmt,
                center_small_fmt,
                set_h2,
                set_sub,
                set_h3,
                set_body,
                set_body_c,
                set_small,
                set_tag,
                set_btn,
                set_btn_c,
                set_pill,
                set_pill_c,
                set_name,
                set_mono,
                set_seg_c,
                set_seg_b,
                set_mono_c,
                width,
                height,
                dpi,
                full_bleed: false,
                settings_style: false,
                caret_client: None,
            })
        }
    }

    pub fn dpi(&self) -> f32 {
        self.dpi
    }

    /// 安装器原型用：把内嵌 PNG 解码成 D2D 位图，保证品牌图标与 assets 一致。
    pub(super) fn load_logo_png(&mut self, bytes: &[u8]) -> anyhow::Result<()> {
        unsafe {
            let factory: IWICImagingFactory =
                CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
            let stream = factory.CreateStream()?;
            stream.InitializeFromMemory(bytes)?;
            let decoder = factory.CreateDecoderFromStream(
                &stream,
                std::ptr::null(),
                WICDecodeMetadataCacheOnLoad,
            )?;
            let frame = decoder.GetFrame(0)?;
            let converter = factory.CreateFormatConverter()?;
            converter.Initialize(
                &frame,
                &GUID_WICPixelFormat32bppPBGRA,
                WICBitmapDitherTypeNone,
                None,
                0.0,
                WICBitmapPaletteTypeCustom,
            )?;
            self.logo = Some(
                self.d2d_context
                    .CreateBitmapFromWicBitmap(&converter, None)?,
            );
        }
        Ok(())
    }

    /// 返回 false 表示没有可用品牌位图，由调用方决定是否降级。
    pub(super) fn draw_logo_bitmap(&mut self, r: theme::Rect) -> bool {
        let Some(bitmap) = &self.logo else {
            return false;
        };
        let dest = D2D_RECT_F {
            left: r.x,
            top: r.y,
            right: r.right(),
            bottom: r.bottom(),
        };
        unsafe {
            let _ = self.d2d_context.DrawBitmap(
                bitmap,
                Some(&dest),
                1.0,
                D2D1_INTERPOLATION_MODE_LINEAR,
                None,
                None,
            );
        }
        true
    }

    /// 最大化/全屏时去掉 24px 透明边距与外阴影，让卡片真正铺满窗口。
    pub fn set_full_bleed(&mut self, full: bool) {
        self.full_bleed = full;
    }

    pub fn set_settings_style(&mut self, settings: bool) {
        self.settings_style = settings;
    }

    /// 光标在客户区内的物理像素位置（x, y, 行高）；没有聚焦输入框时为 None。
    pub fn caret_client_pos(&self) -> Option<(i32, i32, i32)> {
        self.caret_client
            .map(|(x, y, h)| (x.round() as i32, y.round() as i32, h.round() as i32))
    }

    pub fn resize(&mut self, width: u32, height: u32, dpi: f32) -> anyhow::Result<()> {
        if width == 0 || height == 0 {
            return Ok(());
        }
        unsafe {
            if self.width != 0 && self.height != 0 && (width != self.width || height != self.height)
            {
                // ResizeBuffers 前必须先释放 D2D 对后台缓冲的引用，否则 DXGI_ERROR_INVALID_CALL。
                self.d2d_context.SetTarget(None::<&ID2D1Image>);
                self._bitmap = None;
                self._swap.ResizeBuffers(
                    0,
                    width,
                    height,
                    DXGI_FORMAT_UNKNOWN,
                    DXGI_SWAP_CHAIN_FLAG(0),
                )?;
            }
        }
        self.width = width;
        self.height = height;
        self.dpi = dpi;
        Ok(())
    }

    pub(super) fn begin_frame(&mut self) -> anyhow::Result<theme::Layout> {
        if self.width == 0 || self.height == 0 {
            return Ok(theme::layout(1.0, 1.0));
        }
        self.caret_client = None;
        unsafe {
            let surface: IDXGISurface = self._swap.GetBuffer(0)?;
            let props = D2D1_BITMAP_PROPERTIES1 {
                pixelFormat: D2D1_PIXEL_FORMAT {
                    format: DXGI_FORMAT_B8G8R8A8_UNORM,
                    alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
                },
                dpiX: self.dpi,
                dpiY: self.dpi,
                bitmapOptions: D2D1_BITMAP_OPTIONS(3), // TARGET | CANNOT_DRAW
                colorContext: std::mem::ManuallyDrop::new(None),
            };
            let bitmap = self
                .d2d_context
                .CreateBitmapFromDxgiSurface(&surface, Some(&props as *const _))?;
            let image: ID2D1Image = bitmap.cast()?;
            self.d2d_context.SetTarget(&image);
            self._bitmap = Some(bitmap);

            self.rt.SetDpi(self.dpi, self.dpi);
            self.rt.BeginDraw();
            let transparent = D2D1_COLOR_F {
                r: 0.0,
                g: 0.0,
                b: 0.0,
                a: 0.0,
            };
            self.rt.Clear(Some(&transparent as *const _));

            let scale = self.dpi / 96.0;
            let dip_w = self.width as f32 / scale;
            let dip_h = self.height as f32 / scale;
            let l = theme::layout_with_margin(
                dip_w,
                dip_h,
                if self.full_bleed { 0.0 } else { theme::MARGIN },
            );

            // 外阴影：轻量 8 层，最外最淡；最大化时不画阴影，避免边缘发灰。
            if !self.full_bleed {
                for i in 0..8 {
                    let e = (8 - i) as f32 * 1.25;
                    let a = 0.004 + i as f32 * 0.003;
                    let rr = rounded(l.card.expand(e), theme::RADIUS + e);
                    self.brush.SetColor(&color(0.0, 0.0, 0.0, a));
                    self.rt.FillRoundedRectangle(&rr, &self.brush);
                }
            }

            // 卡片 + 1px 描边（最大化时圆角/描边归零，铺满窗口）。
            let radius = if self.full_bleed { 0.0 } else { theme::RADIUS };
            let card_rr = rounded(l.card, radius);
            self.brush.SetColor(&to_d2d(theme::CARD_BG));
            self.rt.FillRoundedRectangle(&card_rr, &self.brush);
            if !self.full_bleed {
                let border = if self.settings_style {
                    theme::Color::rgba(0, 0, 0, 0.05)
                } else {
                    theme::BORDER
                };
                self.brush.SetColor(&to_d2d(border));
                self.rt
                    .DrawRoundedRectangle(&card_rr, &self.brush, 1.0, None);
            }

            // 标题栏分隔线。
            self.rt.DrawLine(
                Vector2::new(l.card.x, l.card.y + theme::TITLEBAR_H),
                Vector2::new(l.card.right(), l.card.y + theme::TITLEBAR_H),
                &self.brush,
                1.0,
                None,
            );

            // 标题 + 窗口按钮。
            self.brush.SetColor(&to_d2d(theme::TEXT));
            let title_rect = D2D_RECT_F {
                left: l.card.x + 16.0,
                top: l.card.y,
                right: l.card.right() - 160.0,
                bottom: l.card.y + theme::TITLEBAR_H,
            };
            draw_simple_text(
                &self.rt,
                &self.brush,
                &self.title_fmt,
                "MiniVoco",
                &title_rect,
            );
            self.brush.SetColor(&to_d2d(theme::MUTED));
            draw_button_icon(&self.rt, &self.brush, &l.min, Icon::Min);
            draw_button_icon(&self.rt, &self.brush, &l.max, Icon::Max);
            draw_button_icon(&self.rt, &self.brush, &l.close, Icon::Close);

            Ok(l)
        }
    }

    pub(super) fn end_frame(&mut self) -> anyhow::Result<()> {
        unsafe {
            self.rt.EndDraw(None, None)?;
            self._swap.Present(1, DXGI_PRESENT(0)).ok()?;
            self._dcomp.Commit()?;
        }
        Ok(())
    }

    pub fn draw(
        &mut self,
        focus: Focus,
        single: &mut TextEditor,
        multi: &mut TextEditor,
        caret_on: bool,
    ) -> anyhow::Result<()> {
        if self.width == 0 || self.height == 0 {
            return Ok(());
        }
        let l = self.begin_frame()?;
        unsafe {
            // 页面标题与说明。
            self.brush.SetColor(&to_d2d(theme::TEXT));
            draw_simple_text(
                &self.rt,
                &self.brush,
                &self.h1_fmt,
                "B2 · 文本与输入已接通",
                &to_rect(l.h1),
            );
            self.brush.SetColor(&to_d2d(theme::MUTED));
            draw_simple_text(
                &self.rt,
                &self.brush,
                &self.body_fmt,
                "DirectWrite 中文 + 字体回退 · 单/多行输入 · 微软拼音 IME · 剪贴板",
                &to_rect(l.subtitle),
            );

            // 字体回退对照：YaHei UI 缺字时由 DWrite 自动回退。
            self.brush.SetColor(&to_d2d(theme::FAINT));
            let fallback_rect = D2D_RECT_F {
                left: l.subtitle.x,
                top: l.subtitle.y + 28.0,
                right: l.subtitle.right(),
                bottom: l.subtitle.y + 50.0,
            };
            draw_simple_text(
                &self.rt,
                &self.brush,
                &self.caption_fmt,
                "字体回退：中文 · かな · 한글 · Café · Ω · ①",
                &fallback_rect,
            );

            // 输入框标签。
            self.brush.SetColor(&to_d2d(theme::TEXT));
            draw_simple_text(
                &self.rt,
                &self.brush,
                &self.label_fmt,
                "单行输入",
                &to_rect(l.single_label),
            );
            draw_simple_text(
                &self.rt,
                &self.brush,
                &self.label_fmt,
                "多行输入（回车换行 · Tab 切换输入框）",
                &to_rect(l.multi_label),
            );

            let single_caret = self.draw_field(
                &l.single,
                single,
                "在此输入：中文 / English / 粘贴 / 拼音候选…",
                false,
                focus == Focus::Single,
                caret_on,
            )?;
            let multi_caret = self.draw_field(
                &l.multi,
                multi,
                "多行输入：第一行回车换行，第二行继续；Ctrl+A / C / V 与 IME 组合串都在这里验证。",
                true,
                focus == Focus::Multi,
                caret_on,
            )?;
            if focus == Focus::Single {
                self.caret_client = single_caret;
            } else if focus == Focus::Multi {
                self.caret_client = multi_caret;
            }

            // 状态行：字符数/光标/选区/组合状态，便于自测断言。
            self.brush.SetColor(&to_d2d(theme::MUTED));
            let status = status_text(focus, single, multi);
            draw_simple_text(
                &self.rt,
                &self.brush,
                &self.status_fmt,
                &status,
                &to_rect(l.status),
            );

            // 底部验收说明。
            self.brush.SetColor(&to_d2d(theme::FAINT));
            let caption_rect = D2D_RECT_F {
                left: l.card.x + 40.0,
                top: l.card.bottom() - 32.0,
                right: l.card.right() - 40.0,
                bottom: l.card.bottom() - 12.0,
            };
            draw_simple_text(
                &self.rt,
                &self.brush,
                &self.caption_fmt,
                "B2 验收：中文/回退 · 单/多行 · IME 组合/候选 · Ctrl+A/C/V · 100/150/200% DPI",
                &caption_rect,
            );
        }
        self.end_frame()
    }

    /// 鼠标位置 -> 编辑器字符索引；用于点击定位光标和拖选。
    pub fn hit_test(
        &self,
        kind: Focus,
        editor: &TextEditor,
        client_x: i32,
        client_y: i32,
    ) -> Option<usize> {
        let scale = self.dpi / 96.0;
        let l = theme::layout_with_margin(
            self.width as f32 / scale,
            self.height as f32 / scale,
            if self.full_bleed { 0.0 } else { theme::MARGIN },
        );
        let (rect, multiline) = match kind {
            Focus::Single => (l.single, false),
            Focus::Multi => (l.multi, true),
            Focus::None => return None,
        };
        let x = client_x as f32 / scale;
        let y = client_y as f32 / scale;
        if !rect.contains(x, y) {
            return None;
        }
        let text = editor.text();
        if text.is_empty() {
            return Some(0);
        }
        let wrap = multiline;
        let width = if multiline {
            rect.w - theme::FIELD_PAD_X * 2.0
        } else {
            100000.0
        };
        let layout =
            unsafe { make_layout(&self.dwrite, &self.editor_fmt, &text, width, wrap).ok()? };
        let lx = x - (rect.x + theme::FIELD_PAD_X) + editor.scroll_x;
        let ly = y - (rect.y + theme::FIELD_PAD_Y) + editor.scroll_y;
        let mut trailing = BOOL(0);
        let mut inside = BOOL(0);
        let mut hm = DWRITE_HIT_TEST_METRICS::default();
        unsafe {
            layout
                .HitTestPoint(lx, ly, &mut trailing, &mut inside, &mut hm)
                .ok()?;
        }
        let total: u32 = text.chars().map(|c| c.len_utf16() as u32).sum();
        let mut pos = hm.textPosition;
        if trailing.as_bool() {
            pos = pos.saturating_add(1);
        }
        Some(editor.utf16_to_char(pos.min(total)))
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_field(
        &mut self,
        rect: &theme::Rect,
        editor: &mut TextEditor,
        placeholder: &str,
        multiline: bool,
        focused: bool,
        caret_on: bool,
    ) -> anyhow::Result<Option<(f32, f32, f32)>> {
        unsafe {
            let scale = self.dpi / 96.0;
            let rr = rounded(*rect, 8.0);
            self.brush.SetColor(&to_d2d(theme::FIELD_BG));
            self.rt.FillRoundedRectangle(&rr, &self.brush);
            self.brush.SetColor(&to_d2d(if focused {
                theme::ACCENT
            } else {
                theme::BORDER
            }));
            self.rt
                .DrawRoundedRectangle(&rr, &self.brush, if focused { 1.5 } else { 1.0 }, None);

            let inner = D2D_RECT_F {
                left: rect.x + theme::FIELD_PAD_X,
                top: rect.y + theme::FIELD_PAD_Y,
                right: rect.right() - theme::FIELD_PAD_X,
                bottom: rect.bottom() - theme::FIELD_PAD_Y,
            };
            let avail_w = (inner.right - inner.left).max(1.0);
            let avail_h = (inner.bottom - inner.top).max(1.0);
            self.rt
                .PushAxisAlignedClip(&inner, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);

            let text = editor.text();
            let caret_data: (f32, f32, f32);

            if text.is_empty() {
                editor.scroll_x = 0.0;
                editor.scroll_y = 0.0;
                self.brush.SetColor(&to_d2d(theme::FAINT));
                draw_simple_text(
                    &self.rt,
                    &self.brush,
                    if multiline {
                        &self.body_fmt
                    } else {
                        &self.editor_fmt
                    },
                    placeholder,
                    &inner,
                );
                caret_data = ((inner.left) * scale, (inner.top) * scale, 22.0 * scale);
            } else {
                let wrap = multiline;
                let layout_w = if multiline { avail_w } else { 100000.0 };
                let layout = make_layout(&self.dwrite, &self.editor_fmt, &text, layout_w, wrap)?;
                if let Some((start, len)) = editor.comp_utf16_range() {
                    let _ = layout.SetUnderline(
                        true,
                        DWRITE_TEXT_RANGE {
                            startPosition: start,
                            length: len,
                        },
                    );
                }

                let mut cx = 0.0f32;
                let mut cy = 0.0f32;
                let mut hm = DWRITE_HIT_TEST_METRICS::default();
                layout
                    .HitTestTextPosition(editor.caret_utf16(), false, &mut cx, &mut cy, &mut hm)
                    .ok();

                let mut tm = DWRITE_TEXT_METRICS::default();
                let _ = layout.GetMetrics(&mut tm);
                if multiline {
                    // 先按内容高度收敛，防止文本变短后仍停在旧滚动位置。
                    let content_h = tm.height.max(hm.height).max(LINE_H);
                    let max_scroll = (content_h - avail_h).max(0.0);
                    editor.scroll_y = editor.scroll_y.clamp(0.0, max_scroll);
                    if cy - editor.scroll_y + hm.height > avail_h {
                        editor.scroll_y = (cy + hm.height - avail_h + 4.0).min(max_scroll);
                    }
                    if cy - editor.scroll_y < 0.0 {
                        editor.scroll_y = cy.min(max_scroll);
                    }
                    editor.scroll_x = 0.0;
                } else {
                    // 单行：按文本宽度收敛，避免短文本仍保留旧横向偏移。
                    let content_w = tm.widthIncludingTrailingWhitespace.max(cx);
                    let max_scroll = (content_w - avail_w + 8.0).max(0.0);
                    editor.scroll_x = editor.scroll_x.clamp(0.0, max_scroll);
                    if cx - editor.scroll_x > avail_w - 2.0 {
                        editor.scroll_x = (cx - avail_w + 8.0).min(max_scroll);
                    }
                    if cx - editor.scroll_x < 0.0 {
                        editor.scroll_x = cx.min(max_scroll);
                    }
                    editor.scroll_y = 0.0;
                }

                let origin =
                    Vector2::new(inner.left - editor.scroll_x, inner.top - editor.scroll_y);

                // 选区：DWrite 按行返回矩形。
                if let Some((a, b)) = editor.selection() {
                    let ua = editor.char_to_utf16(a);
                    let ub = editor.char_to_utf16(b);
                    let mut cap = 32usize;
                    loop {
                        let mut metrics = vec![DWRITE_HIT_TEST_METRICS::default(); cap];
                        let mut actual = 0u32;
                        let res = layout.HitTestTextRange(
                            ua,
                            ub - ua,
                            0.0,
                            0.0,
                            Some(&mut metrics),
                            &mut actual,
                        );
                        if res.is_ok() {
                            self.brush.SetColor(&to_d2d(theme::SELECTION));
                            for m in metrics.iter().take(actual as usize) {
                                let r = D2D_RECT_F {
                                    left: origin.X + m.left,
                                    top: origin.Y + m.top,
                                    right: origin.X + m.left + m.width,
                                    bottom: origin.Y + m.top + m.height,
                                };
                                self.rt.FillRectangle(&r, &self.brush);
                            }
                            break;
                        }
                        if cap >= 512 {
                            break;
                        }
                        cap = (cap * 2).min(512);
                    }
                }

                self.brush.SetColor(&to_d2d(theme::TEXT));
                self.rt
                    .DrawTextLayout(origin, &layout, &self.brush, D2D1_DRAW_TEXT_OPTIONS_NONE);

                let caret_x = origin.X + cx;
                let caret_y = origin.Y + cy;
                let caret_h = hm.height.max(LINE_H - 4.0);
                // IME 组合串：DWrite 下划线之外再画一条清楚的蓝色下划线。
                if let Some((start, len)) = editor.comp_utf16_range() {
                    let mut cap = 32usize;
                    loop {
                        let mut metrics = vec![DWRITE_HIT_TEST_METRICS::default(); cap];
                        let mut actual = 0u32;
                        let res = layout.HitTestTextRange(
                            start,
                            len,
                            0.0,
                            0.0,
                            Some(&mut metrics),
                            &mut actual,
                        );
                        if res.is_ok() {
                            self.brush.SetColor(&to_d2d(theme::ACCENT));
                            for m in metrics.iter().take(actual as usize) {
                                let y = origin.Y + m.top + m.height - 1.0;
                                self.rt.DrawLine(
                                    Vector2::new(origin.X + m.left, y),
                                    Vector2::new(origin.X + m.left + m.width, y),
                                    &self.brush,
                                    1.8,
                                    None,
                                );
                            }
                            break;
                        }
                        if cap >= 512 {
                            break;
                        }
                        cap = (cap * 2).min(512);
                    }
                }

                if focused && caret_on {
                    self.brush.SetColor(&to_d2d(theme::ACCENT));
                    self.rt.DrawLine(
                        Vector2::new(caret_x, caret_y + 2.0),
                        Vector2::new(caret_x, caret_y + caret_h),
                        &self.brush,
                        1.5,
                        None,
                    );
                }
                caret_data = (caret_x * scale, (caret_y + 2.0) * scale, caret_h * scale);
            }

            self.rt.PopAxisAlignedClip();
            Ok(if focused { Some(caret_data) } else { None })
        }
    }
}

fn status_text(focus: Focus, single: &TextEditor, multi: &TextEditor) -> String {
    let sel = |e: &TextEditor| -> usize { e.selection().map(|(a, b)| b - a).unwrap_or(0) };
    let comp = |e: &TextEditor| -> String {
        match e.comp {
            Some(c) => format!(" · IME 组合中 {} 字", c.len),
            None => String::new(),
        }
    };
    format!(
        "焦点：{} · 单行 {} 字 / 光标 {} / 选区 {}{} · 多行 {} 字 / 光标 {} / 选区 {}{}",
        focus.label(),
        single.len(),
        single.caret,
        sel(single),
        comp(single),
        multi.len(),
        multi.caret,
        sel(multi),
        comp(multi),
    )
}

fn make_fmt_family(
    dwrite: &IDWriteFactory,
    family: windows::core::PCWSTR,
    size: f32,
    weight: windows::Win32::Graphics::DirectWrite::DWRITE_FONT_WEIGHT,
) -> windows::core::Result<IDWriteTextFormat> {
    unsafe {
        let fmt = dwrite.CreateTextFormat(
            family,
            None,
            weight,
            DWRITE_FONT_STYLE_NORMAL,
            DWRITE_FONT_STRETCH_NORMAL,
            size,
            w!("zh-CN"),
        )?;
        fmt.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_LEADING)?;
        fmt.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_NEAR)?;
        Ok(fmt)
    }
}

fn make_fmt(
    dwrite: &IDWriteFactory,
    size: f32,
    weight: windows::Win32::Graphics::DirectWrite::DWRITE_FONT_WEIGHT,
) -> windows::core::Result<IDWriteTextFormat> {
    unsafe {
        let fmt = dwrite.CreateTextFormat(
            FONT_FAMILY,
            None,
            weight,
            DWRITE_FONT_STYLE_NORMAL,
            DWRITE_FONT_STRETCH_NORMAL,
            size,
            w!("zh-CN"),
        )?;
        fmt.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_LEADING)?;
        fmt.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_NEAR)?;
        Ok(fmt)
    }
}

unsafe fn make_layout(
    dwrite: &IDWriteFactory,
    fmt: &IDWriteTextFormat,
    text: &str,
    width: f32,
    wrap: bool,
) -> anyhow::Result<IDWriteTextLayout> {
    let wide = wide(text);
    let layout = dwrite.CreateTextLayout(&wide, fmt, width, 100000.0)?;
    layout.SetWordWrapping(if wrap {
        DWRITE_WORD_WRAPPING_WRAP
    } else {
        DWRITE_WORD_WRAPPING_NO_WRAP
    })?;
    layout.SetLineSpacing(DWRITE_LINE_SPACING_METHOD_UNIFORM, LINE_H, 19.0)?;
    Ok(layout)
}

pub(super) fn to_rect(r: theme::Rect) -> D2D_RECT_F {
    D2D_RECT_F {
        left: r.x,
        top: r.y,
        right: r.right(),
        bottom: r.bottom(),
    }
}

pub(super) fn draw_simple_text(
    rt: &ID2D1RenderTarget,
    brush: &ID2D1SolidColorBrush,
    fmt: &IDWriteTextFormat,
    text: &str,
    rect: &D2D_RECT_F,
) {
    let wide = wide(text);
    unsafe {
        rt.DrawText(
            &wide,
            fmt,
            rect as *const _,
            brush,
            D2D1_DRAW_TEXT_OPTIONS_NONE,
            DWRITE_MEASURING_MODE_NATURAL,
        );
    }
}

#[derive(Clone, Copy)]
enum Icon {
    Min,
    Max,
    Close,
}

fn draw_button_icon(
    rt: &ID2D1RenderTarget,
    brush: &ID2D1SolidColorBrush,
    r: &theme::Rect,
    icon: Icon,
) {
    let cx = r.x + r.w * 0.5;
    let cy = r.y + r.h * 0.5;
    unsafe {
        match icon {
            Icon::Min => {
                rt.DrawLine(
                    Vector2::new(cx - 5.0, cy),
                    Vector2::new(cx + 5.0, cy),
                    brush,
                    1.4,
                    None,
                );
            }
            Icon::Max => {
                let rr = D2D_RECT_F {
                    left: cx - 4.0,
                    top: cy - 4.0,
                    right: cx + 4.0,
                    bottom: cy + 4.0,
                };
                rt.DrawRectangle(&rr as *const _, brush, 1.4, None);
            }
            Icon::Close => {
                rt.DrawLine(
                    Vector2::new(cx - 4.5, cy - 4.5),
                    Vector2::new(cx + 4.5, cy + 4.5),
                    brush,
                    1.4,
                    None,
                );
                rt.DrawLine(
                    Vector2::new(cx + 4.5, cy - 4.5),
                    Vector2::new(cx - 4.5, cy + 4.5),
                    brush,
                    1.4,
                    None,
                );
            }
        }
    }
}

pub(super) fn rounded(r: theme::Rect, radius: f32) -> D2D1_ROUNDED_RECT {
    D2D1_ROUNDED_RECT {
        rect: D2D_RECT_F {
            left: r.x,
            top: r.y,
            right: r.right(),
            bottom: r.bottom(),
        },
        radiusX: radius,
        radiusY: radius,
    }
}

pub(super) fn to_d2d(c: theme::Color) -> D2D1_COLOR_F {
    D2D1_COLOR_F {
        r: c.r,
        g: c.g,
        b: c.b,
        a: c.a,
    }
}

fn color(r: f32, g: f32, b: f32, a: f32) -> D2D1_COLOR_F {
    D2D1_COLOR_F { r, g, b, a }
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

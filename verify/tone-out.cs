using System;
using System.Runtime.InteropServices;
using System.Text;
using System.Threading;

public static class ToneOut
{
    [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)]
    public struct WAVEOUTCAPS
    {
        public ushort wMid;
        public ushort wPid;
        public uint vDriverVersion;
        [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 32)]
        public string szPname;
        public uint dwFormats;
        public ushort wChannels;
        public ushort wReserved1;
        public uint dwSupport;
    }

    [StructLayout(LayoutKind.Sequential)]
    public struct WAVEFORMATEX
    {
        public ushort wFormatTag;
        public ushort nChannels;
        public uint nSamplesPerSec;
        public uint nAvgBytesPerSec;
        public ushort nBlockAlign;
        public ushort wBitsPerSample;
        public ushort cbSize;
    }

    [StructLayout(LayoutKind.Sequential)]
    public struct WAVEHDR
    {
        public IntPtr lpData;
        public uint dwBufferLength;
        public uint dwBytesRecorded;
        public IntPtr dwUser;
        public uint dwFlags;
        public uint dwLoops;
        public IntPtr lpNext;
        public IntPtr reserved;
    }

    [DllImport("winmm.dll")]
    public static extern uint waveOutGetNumDevs();

    [DllImport("winmm.dll", CharSet = CharSet.Unicode)]
    public static extern uint waveOutGetDevCaps(UIntPtr uDeviceID, ref WAVEOUTCAPS caps, uint size);

    [DllImport("winmm.dll")]
    public static extern uint waveOutOpen(out IntPtr hwo, UIntPtr uDeviceID, ref WAVEFORMATEX pwfx,
        IntPtr dwCallback, IntPtr dwInstance, uint fdwOpen);

    [DllImport("winmm.dll")]
    public static extern uint waveOutPrepareHeader(IntPtr hwo, IntPtr pwh, uint cbwh);

    [DllImport("winmm.dll")]
    public static extern uint waveOutWrite(IntPtr hwo, IntPtr pwh, uint cbwh);

    [DllImport("winmm.dll")]
    public static extern uint waveOutUnprepareHeader(IntPtr hwo, IntPtr pwh, uint cbwh);

    [DllImport("winmm.dll")]
    public static extern uint waveOutClose(IntPtr hwo);

    [DllImport("winmm.dll")]
    public static extern uint waveOutSetVolume(IntPtr hwo, uint dwVolume);

    public static string ListDevices()
    {
        var sb = new StringBuilder();
        uint n = waveOutGetNumDevs();
        for (uint i = 0; i < n; i++)
        {
            var caps = new WAVEOUTCAPS();
            if (waveOutGetDevCaps(new UIntPtr(i), ref caps, (uint)Marshal.SizeOf(caps)) == 0)
            {
                if (sb.Length > 0) sb.Append(" | ");
                sb.Append(i).Append(':').Append(caps.szPname);
            }
        }
        return sb.ToString();
    }

    public static int FindDevice(string match)
    {
        uint n = waveOutGetNumDevs();
        for (uint i = 0; i < n; i++)
        {
            var caps = new WAVEOUTCAPS();
            if (waveOutGetDevCaps(new UIntPtr(i), ref caps, (uint)Marshal.SizeOf(caps)) == 0
                && caps.szPname != null
                && caps.szPname.IndexOf(match, StringComparison.OrdinalIgnoreCase) >= 0)
            {
                return (int)i;
            }
        }
        return -1;
    }

    /// <summary>Play a sine tone to the first output device whose name contains match.</summary>
    public static int Play(string match, int freq, int ms, string timeFile)
    {
        int dev = FindDevice(match);
        if (dev < 0) return -2;
        const int rate = 48000;
        int n = rate * ms / 1000;
        short[] data = new short[n * 2];
        for (int i = 0; i < n; i++)
        {
            short v = (short)(Math.Sin(2 * Math.PI * freq * i / rate) * 20000);
            data[i * 2] = v;
            data[i * 2 + 1] = v;
        }
        var wfx = new WAVEFORMATEX
        {
            wFormatTag = 1,
            nChannels = 2,
            nSamplesPerSec = rate,
            nAvgBytesPerSec = rate * 4,
            nBlockAlign = 4,
            wBitsPerSample = 16,
            cbSize = 0
        };
        IntPtr hwo;
        uint r = waveOutOpen(out hwo, new UIntPtr((uint)dev), ref wfx, IntPtr.Zero, IntPtr.Zero, 0);
        if (r != 0) return -(int)r;
        waveOutSetVolume(hwo, 0xFFFFFFFF);
        IntPtr buf = Marshal.AllocHGlobal(data.Length * 2);
        Marshal.Copy(data, 0, buf, data.Length);
        var hdr = new WAVEHDR { lpData = buf, dwBufferLength = (uint)(data.Length * 2) };
        int hsz = Marshal.SizeOf(hdr);
        IntPtr hp = Marshal.AllocHGlobal(hsz);
        Marshal.StructureToPtr(hdr, hp, false);
        waveOutPrepareHeader(hwo, hp, (uint)hsz);
        if (!string.IsNullOrEmpty(timeFile))
        {
            System.IO.File.WriteAllText(timeFile,
                DateTimeOffset.UtcNow.ToUnixTimeMilliseconds().ToString());
        }
        r = waveOutWrite(hwo, hp, (uint)hsz);
        Thread.Sleep(ms + 150);
        waveOutUnprepareHeader(hwo, hp, (uint)hsz);
        Marshal.FreeHGlobal(hp);
        Marshal.FreeHGlobal(buf);
        waveOutClose(hwo);
        return r == 0 ? 0 : -(int)r;
    }

    /// <summary>Play a 16-bit PCM WAV to the first output device whose name contains match.</summary>
    public static int PlayWav(string match, string wavPath, string timeFile)
    {
        int dev = FindDevice(match);
        if (dev < 0) return -2;
        byte[] b = System.IO.File.ReadAllBytes(wavPath);
        if (b.Length < 44 || b[0] != 'R' || b[1] != 'I' || b[2] != 'F' || b[3] != 'F')
            return -3;
        int rate = 16000, ch = 1, bits = 16, dataOff = -1, dataLen = 0;
        int pos = 12;
        while (pos + 8 <= b.Length)
        {
            string id = System.Text.Encoding.ASCII.GetString(b, pos, 4);
            int size = BitConverter.ToInt32(b, pos + 4);
            int body = pos + 8;
            if (id == "fmt " && size >= 16)
            {
                ch = BitConverter.ToInt16(b, body + 2);
                rate = BitConverter.ToInt32(b, body + 4);
                bits = BitConverter.ToInt16(b, body + 14);
            }
            else if (id == "data")
            {
                dataOff = body;
                dataLen = Math.Min(size, b.Length - body);
                break;
            }
            pos = body + size + (size & 1);
        }
        if (dataOff < 0 || bits != 16 || (ch != 1 && ch != 2)) return -4;
        int frames = dataLen / (2 * ch);
        short[] data = new short[frames * 2];
        for (int i = 0; i < frames; i++)
        {
            short l = BitConverter.ToInt16(b, dataOff + i * 2 * ch);
            short r = ch == 2 ? BitConverter.ToInt16(b, dataOff + i * 2 * ch + 2) : l;
            data[i * 2] = l;
            data[i * 2 + 1] = r;
        }
        var wfx = new WAVEFORMATEX
        {
            wFormatTag = 1,
            nChannels = 2,
            nSamplesPerSec = (uint)rate,
            nAvgBytesPerSec = (uint)(rate * 4),
            nBlockAlign = 4,
            wBitsPerSample = 16,
            cbSize = 0
        };
        IntPtr hwo;
        uint rc = waveOutOpen(out hwo, new UIntPtr((uint)dev), ref wfx, IntPtr.Zero, IntPtr.Zero, 0);
        if (rc != 0) return -(int)rc;
        waveOutSetVolume(hwo, 0xFFFFFFFF);
        IntPtr buf = Marshal.AllocHGlobal(data.Length * 2);
        Marshal.Copy(data, 0, buf, data.Length);
        var hdr = new WAVEHDR { lpData = buf, dwBufferLength = (uint)(data.Length * 2) };
        int hsz = Marshal.SizeOf(hdr);
        IntPtr hp = Marshal.AllocHGlobal(hsz);
        Marshal.StructureToPtr(hdr, hp, false);
        waveOutPrepareHeader(hwo, hp, (uint)hsz);
        if (!string.IsNullOrEmpty(timeFile))
            System.IO.File.WriteAllText(timeFile, DateTimeOffset.UtcNow.ToUnixTimeMilliseconds().ToString());
        rc = waveOutWrite(hwo, hp, (uint)hsz);
        int ms = (int)(frames * 1000L / rate) + 200;
        Thread.Sleep(ms);
        waveOutUnprepareHeader(hwo, hp, (uint)hsz);
        Marshal.FreeHGlobal(hp);
        Marshal.FreeHGlobal(buf);
        waveOutClose(hwo);
        return rc == 0 ? 0 : -(int)rc;
    }
}

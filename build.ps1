# Builds HS80BatteryTray.exe from hs80-tray\ (Rust) and embeds headphones.ico + version info.
# Uses the portable Rust from ..\_tools\rust if it is there, otherwise cargo from PATH (https://rustup.rs).
# The build cache goes to %TEMP%\hs80-tray-target.
$ErrorActionPreference = 'Stop'
$here  = $PSScriptRoot
$tools = Join-Path $here '..\_tools\rust'
if (Test-Path (Join-Path $tools "cargo\bin\cargo.exe")) {
    $env:RUSTUP_HOME = Join-Path $tools 'rustup'
    $env:CARGO_HOME  = Join-Path $tools 'cargo'
    $env:PATH = (Join-Path $tools 'cargo\bin') + ';' + $env:PATH
} elseif (-not (Get-Command cargo -ErrorAction SilentlyContinue)) {
    throw "Rust is not installed: get it from https://rustup.rs"
}
$env:CARGO_TARGET_DIR = Join-Path $env:TEMP 'hs80-tray-target'

Push-Location (Join-Path $here 'hs80-tray')
try { cargo build --release; if ($LASTEXITCODE) { throw 'cargo build failed' } } finally { Pop-Location }

$exe = Join-Path $here 'HS80BatteryTray.exe'
$running = Get-Process HS80BatteryTray -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq $exe }
$running | Stop-Process -Force
Start-Sleep -Milliseconds 300
Copy-Item (Join-Path $env:CARGO_TARGET_DIR 'release\HS80BatteryTray.exe') $exe -Force

# --- embed resources (no rc.exe/windres needed) ------------------------------
Add-Type @"
using System; using System.IO; using System.Text; using System.Collections.Generic; using System.Runtime.InteropServices;
public static class Res {
    [DllImport("kernel32.dll", SetLastError=true, CharSet=CharSet.Unicode)] static extern IntPtr BeginUpdateResource(string f, bool del);
    [DllImport("kernel32.dll", SetLastError=true)] static extern bool UpdateResource(IntPtr h, IntPtr type, IntPtr name, ushort lang, byte[] data, int size);
    [DllImport("kernel32.dll", SetLastError=true)] static extern bool EndUpdateResource(IntPtr h, bool discard);

    // VS_VERSIONINFO-style node: wLength, wValueLength, wType, key, pad, value, pad, children
    static byte[] Node(string key, byte[] value, int valueLen, bool text, List<byte[]> kids) {
        var ms = new MemoryStream(); var w = new BinaryWriter(ms);
        w.Write((ushort)0); w.Write((ushort)valueLen); w.Write((ushort)(text ? 1 : 0));
        w.Write(Encoding.Unicode.GetBytes(key + "\0"));
        while (ms.Length % 4 != 0) w.Write((byte)0);
        if (value != null) w.Write(value);
        if (kids != null) foreach (var k in kids) { while (ms.Length % 4 != 0) w.Write((byte)0); w.Write(k); }
        var b = ms.ToArray(); b[0] = (byte)(b.Length & 0xFF); b[1] = (byte)(b.Length >> 8);
        return b;
    }
    static byte[] Str(string key, string val) { return Node(key, Encoding.Unicode.GetBytes(val + "\0"), val.Length + 1, true, null); }

    public static byte[] Version(int a, int b, int c, int d, string[] kv) {
        var ffi = new MemoryStream(); var w = new BinaryWriter(ffi);
        uint ms = (uint)((a << 16) | b), ls = (uint)((c << 16) | d);
        w.Write(0xFEEF04BDu); w.Write(0x00010000u); w.Write(ms); w.Write(ls); w.Write(ms); w.Write(ls);
        w.Write(0x3Fu); w.Write(0u); w.Write(0x40004u); w.Write(1u); w.Write(0u); w.Write(0u); w.Write(0u);
        var strings = new List<byte[]>();
        for (int i = 0; i < kv.Length; i += 2) strings.Add(Str(kv[i], kv[i + 1]));
        var table = Node("040904B0", null, 0, true, strings);
        var sfi = Node("StringFileInfo", null, 0, true, new List<byte[]> { table });
        var var = Node("Translation", BitConverter.GetBytes((uint)0x04B00409), 4, false, null);
        var vfi = Node("VarFileInfo", null, 0, true, new List<byte[]> { var });
        return Node("VS_VERSION_INFO", ffi.ToArray(), 52, false, new List<byte[]> { sfi, vfi });
    }

    public static void Embed(string exe, string ico, byte[] version) {
        var data = File.ReadAllBytes(ico);
        int count = BitConverter.ToUInt16(data, 4);
        IntPtr h = BeginUpdateResource(exe, false);
        if (h == IntPtr.Zero) throw new Exception("BeginUpdateResource failed: " + Marshal.GetLastWin32Error());
        var grp = new MemoryStream(); var g = new BinaryWriter(grp);
        g.Write((ushort)0); g.Write((ushort)1); g.Write((ushort)count);
        for (int i = 0; i < count; i++) {
            int e = 6 + 16 * i;
            int size = BitConverter.ToInt32(data, e + 8), off = BitConverter.ToInt32(data, e + 12);
            var img = new byte[size]; Array.Copy(data, off, img, 0, size);
            if (!UpdateResource(h, (IntPtr)3, (IntPtr)(i + 1), 0, img, img.Length)) throw new Exception("RT_ICON failed");
            g.Write(data, e, 12);            // width, height, colors, reserved, planes, bitcount, bytes
            g.Write((ushort)(i + 1));        // resource id
        }
        var gb = grp.ToArray();
        if (!UpdateResource(h, (IntPtr)14, (IntPtr)1, 0, gb, gb.Length)) throw new Exception("RT_GROUP_ICON failed");
        if (!UpdateResource(h, (IntPtr)16, (IntPtr)1, 1033, version, version.Length)) throw new Exception("RT_VERSION failed");
        if (!EndUpdateResource(h, false)) throw new Exception("EndUpdateResource failed: " + Marshal.GetLastWin32Error());
    }
}
"@

$ver = [Res]::Version(2, 0, 1, 0, @(
    'CompanyName',      'HS80 Battery Tray',
    'FileDescription',  'HS80 Battery Tray',
    'FileVersion',      '2.0.1.0',
    'InternalName',     'HS80BatteryTray',
    'OriginalFilename', 'HS80BatteryTray.exe',
    'ProductName',      'HS80 Battery Tray',
    'ProductVersion',   '2.0.1.0',
    'Comments',         'Corsair HS80 RGB Wireless battery level in the tray, without iCUE'
))
[Res]::Embed($exe, (Join-Path $here 'headphones.ico'), $ver)
Write-Host "Built $exe"
if ($running) { Start-Process $exe }

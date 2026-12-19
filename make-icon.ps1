# Draws the headphones app icon (headphones.ico, sizes 16..256) with System.Drawing.
Add-Type -AssemblyName System.Drawing
$out = Join-Path $PSScriptRoot 'headphones.ico'

function New-HeadphonesPng([int]$s) {
    $bmp = New-Object System.Drawing.Bitmap $s, $s
    $g = [System.Drawing.Graphics]::FromImage($bmp)
    $g.SmoothingMode = 'AntiAlias'; $g.PixelOffsetMode = 'HighQuality'
    $g.Clear([System.Drawing.Color]::Transparent)
    $k = $s / 256.0

    # headband: thick arc
    $band = New-Object System.Drawing.Pen ([System.Drawing.Color]::FromArgb(255, 70, 76, 86)), ([float](26 * $k))
    $band.StartCap = 'Round'; $band.EndCap = 'Round'
    $g.DrawArc($band, [float](38 * $k), [float](30 * $k), [float](180 * $k), [float](180 * $k), 180, 180)
    # band highlight
    $hl = New-Object System.Drawing.Pen ([System.Drawing.Color]::FromArgb(255, 112, 120, 134)), ([float](8 * $k))
    $hl.StartCap = 'Round'; $hl.EndCap = 'Round'
    $g.DrawArc($hl, [float](38 * $k), [float](30 * $k), [float](180 * $k), [float](180 * $k), 200, 140)

    function RoundRect($x, $y, $w, $h, $r) {
        $p = New-Object System.Drawing.Drawing2D.GraphicsPath
        $p.AddArc($x, $y, $r, $r, 180, 90); $p.AddArc($x + $w - $r, $y, $r, $r, 270, 90)
        $p.AddArc($x + $w - $r, $y + $h - $r, $r, $r, 0, 90); $p.AddArc($x, $y + $h - $r, $r, $r, 90, 90)
        $p.CloseFigure(); return $p
    }
    $cupOuter = New-Object System.Drawing.SolidBrush ([System.Drawing.Color]::FromArgb(255, 34, 197, 94))
    $cupInner = New-Object System.Drawing.SolidBrush ([System.Drawing.Color]::FromArgb(255, 21, 128, 61))
    $pad      = New-Object System.Drawing.SolidBrush ([System.Drawing.Color]::FromArgb(255, 70, 76, 86))
    foreach ($left in @($true, $false)) {
        $x = if ($left) { 22 } else { 176 }
        $padX = if ($left) { 56 } else { 168 }
        # ear pad (towards the head)
        $pp = RoundRect ([float]($padX * $k)) ([float](126 * $k)) ([float](32 * $k)) ([float](104 * $k)) ([float](26 * $k))
        $g.FillPath($pad, $pp)
        # cup
        $cp = RoundRect ([float]($x * $k)) ([float](112 * $k)) ([float](58 * $k)) ([float](132 * $k)) ([float](40 * $k))
        $g.FillPath($cupOuter, $cp)
        $ip = RoundRect ([float](($x + 14) * $k)) ([float](132 * $k)) ([float](30 * $k)) ([float](92 * $k)) ([float](26 * $k))
        $g.FillPath($cupInner, $ip)
    }
    $g.Dispose()
    $ms = New-Object System.IO.MemoryStream
    $bmp.Save($ms, [System.Drawing.Imaging.ImageFormat]::Png); $bmp.Dispose()
    return ,$ms.ToArray()
}

$sizes = 16, 24, 32, 48, 256
$pngs = foreach ($s in $sizes) { ,(New-HeadphonesPng $s) }

# ICO container with PNG-compressed entries
$fs = [System.IO.File]::Create($out)
$bw = New-Object System.IO.BinaryWriter $fs
$bw.Write([uint16]0); $bw.Write([uint16]1); $bw.Write([uint16]$sizes.Count)
$offset = 6 + 16 * $sizes.Count
for ($i = 0; $i -lt $sizes.Count; $i++) {
    $s = $sizes[$i]; $d = $pngs[$i]
    $bw.Write([byte]($s % 256)); $bw.Write([byte]($s % 256)); $bw.Write([byte]0); $bw.Write([byte]0)
    $bw.Write([uint16]1); $bw.Write([uint16]32); $bw.Write([uint32]$d.Length); $bw.Write([uint32]$offset)
    $offset += $d.Length
}
foreach ($d in $pngs) { $bw.Write($d) }
$bw.Close()
[System.IO.File]::WriteAllBytes((Join-Path $env:TEMP 'hs80-icon-preview.png'), $pngs[-1])
Write-Host "Saved $out"

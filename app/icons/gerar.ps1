# Gera os ícones do app. Até 24 px usa 4 peças, porque as 8 da marca borram.
Add-Type -AssemblyName System.Drawing
function Png($n) {
    $b = New-Object Drawing.Bitmap $n, $n; $g = [Drawing.Graphics]::FromImage($b)
    $g.SmoothingMode = 'AntiAlias'; $g.PixelOffsetMode = 'HighQuality'; $g.ScaleTransform($n / 256, $n / 256)
    # Fundo claro: na barra de tarefas escura, as peças sozinhas sumiriam.
    $f = New-Object Drawing.Drawing2D.GraphicsPath; $r = 88
    $f.AddArc(0, 0, $r, $r, 180, 90); $f.AddArc(256 - $r, 0, $r, $r, 270, 90); $f.AddArc(256 - $r, 256 - $r, $r, $r, 0, 90); $f.AddArc(0, 256 - $r, $r, $r, 90, 90); $f.CloseFigure()
    $g.FillPath((New-Object Drawing.SolidBrush ([Drawing.ColorTranslator]::FromHtml('#e8eef0'))), $f)
    $tinta = New-Object Drawing.SolidBrush ([Drawing.ColorTranslator]::FromHtml('#143039')); $fora = New-Object Drawing.SolidBrush ([Drawing.ColorTranslator]::FromHtml('#b3261e'))
    if ($n -le 24) { $l = 80; $pos = @(40, 136); $c = 176; $m = 50 } else { $l = 46; $pos = @(41, 104, 167); $c = 190; $m = 33 }
    foreach ($y in $pos) { foreach ($x in $pos) { if ($y -eq $pos[0] -and $x -eq $pos[-1]) { continue }; $g.FillRectangle($tinta, $x, $y, $l, $l) } }
    $cy = $pos[0] + $l / 2
    $g.FillPolygon($fora, [Drawing.PointF[]]@((New-Object Drawing.PointF $c, ($cy - $m)), (New-Object Drawing.PointF ($c + $m), $cy), (New-Object Drawing.PointF $c, ($cy + $m)), (New-Object Drawing.PointF ($c - $m), $cy)))
    $s = New-Object IO.MemoryStream; $b.Save($s, 'Png'); $g.Dispose(); $b.Dispose(); , $s.ToArray()
}
$tam = 16, 20, 24, 32, 48, 64, 128, 256
$png = $tam | ForEach-Object { , (Png $_) }
$s = New-Object IO.MemoryStream; $w = New-Object IO.BinaryWriter $s
$w.Write([uint16]0); $w.Write([uint16]1); $w.Write([uint16]$tam.Count); $p = 6 + 16 * $tam.Count
for ($i = 0; $i -lt $tam.Count; $i++) {
    $w.Write([byte]($tam[$i] % 256)); $w.Write([byte]($tam[$i] % 256)); $w.Write([uint16]0); $w.Write([uint16]1); $w.Write([uint16]32)
    $w.Write([uint32]$png[$i].Length); $w.Write([uint32]$p); $p += $png[$i].Length
}
$png | ForEach-Object { $w.Write([byte[]]$_) }
[IO.File]::WriteAllBytes("$PSScriptRoot\icon.ico", $s.ToArray())
[IO.File]::WriteAllBytes("$PSScriptRoot\bandeja.png", $png[3])
[IO.File]::WriteAllBytes("$PSScriptRoot\icon.png", $png[7])

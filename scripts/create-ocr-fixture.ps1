param([Parameter(Mandatory=$true)][string]$OutputDirectory)
# Generated public QA text only. Run with Windows PowerShell/System.Drawing.
$ErrorActionPreference='Stop'
if(Test-Path -LiteralPath $OutputDirectory){throw 'Fixture directory must be new.'}
$null=New-Item -ItemType Directory -Path $OutputDirectory
Add-Type -AssemblyName System.Drawing
$bitmap=New-Object Drawing.Bitmap 960,240
$graphics=[Drawing.Graphics]::FromImage($bitmap)
$font=New-Object Drawing.Font 'Arial',90,([Drawing.FontStyle]::Bold)
try {
    $graphics.Clear([Drawing.Color]::White)
    $graphics.TextRenderingHint=[Drawing.Text.TextRenderingHint]::AntiAliasGridFit
    $graphics.DrawString('EXIT 123',$font,[Drawing.Brushes]::Black,[single]40,[single]40)
    $path=Join-Path $OutputDirectory 'synthetic-exit-123.png'
    $bitmap.Save($path,[Drawing.Imaging.ImageFormat]::Png)
    $metadata=[pscustomobject]@{generator='create-ocr-fixture-v1';expected='EXIT123';file='synthetic-exit-123.png';width=960;height=240;font=$font.Name;sha256=(Get-FileHash -LiteralPath $path -Algorithm SHA256).Hash.ToLowerInvariant()} | ConvertTo-Json
    [IO.File]::WriteAllText((Join-Path $OutputDirectory 'fixture.json'),$metadata,[Text.UTF8Encoding]::new($false))
} finally { $font.Dispose();$graphics.Dispose();$bitmap.Dispose() }

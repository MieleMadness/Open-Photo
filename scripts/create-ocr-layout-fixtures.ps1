param([Parameter(Mandatory=$true)][string]$OutputDirectory,[switch]$Crowded,[switch]$Rotated)
$ErrorActionPreference='Stop'
if($Crowded -and $Rotated){throw 'Choose one fixture mode.'}
if(Test-Path -LiteralPath $OutputDirectory){throw 'Fixture directory must be new.'}
$null=New-Item -ItemType Directory -Path $OutputDirectory
Add-Type -AssemblyName System.Drawing
$cases=@(
    @{id='two-lines';width=960;height=480;size=56;style=[Drawing.FontStyle]::Bold;lines=@(@{text='EXIT 123';x=40;y=60},@{text='OPEN 456';x=40;y=240});expected='EXIT123OPEN456'},
    @{id='left-top-edge';width=640;height=240;size=52;style=[Drawing.FontStyle]::Regular;lines=@(@{text='EXIT 123';x=0;y=0});expected='EXIT123'},
    @{id='right-edge';width=640;height=240;size=52;style=[Drawing.FontStyle]::Bold;lines=@(@{text='OPEN 456';x=-1;y=80});expected='OPEN456'}
)
if($Crowded){
    $cases=@(
        @{id='close-lines';width=960;height=360;size=56;style=[Drawing.FontStyle]::Bold;lines=@(@{text='EXIT 123';x=40;y=40},@{text='OPEN 456';x=40;y=108});expected='EXIT123OPEN456'},
        @{id='close-columns';width=960;height=240;size=56;style=[Drawing.FontStyle]::Bold;lines=@(@{text='EXIT 123';x=40;y=60},@{text='OPEN 456';x=430;y=60});expected='EXIT123OPEN456'}
    )
}
if($Rotated){
    $cases=@(0,-5,5,90,270|ForEach-Object {
        $id=if($_ -eq -5){'tilt-minus5'}elseif($_ -eq 5){'tilt-plus5'}elseif($_ -eq 90){'quarter-turn'}elseif($_ -eq 270){'quarter-turn-left'}else{'upright'}
        @{id=$id;width=960;height=360;size=72;style=[Drawing.FontStyle]::Bold;lines=@(@{text='EXIT 123';x=40;y=100});expected='EXIT123';angle=$_}
    })
}
$records=@()
foreach($case in $cases){
    $bitmap=New-Object Drawing.Bitmap $case.width,$case.height
    $graphics=[Drawing.Graphics]::FromImage($bitmap)
    $font=New-Object Drawing.Font 'Arial',$case.size,$case.style
    try {
        $graphics.Clear([Drawing.Color]::White)
        $graphics.TextRenderingHint=[Drawing.Text.TextRenderingHint]::AntiAliasGridFit
        if($Rotated -and $case.angle -notin @(90,270)){
            $graphics.TranslateTransform([single]($case.width/2),[single]($case.height/2))
            $graphics.RotateTransform([single]$case.angle)
            $graphics.TranslateTransform([single](-$case.width/2),[single](-$case.height/2))
        }
        foreach($line in $case.lines){
            $x=[single]$line.x
            if($x -lt 0){$x=[single]($case.width-$graphics.MeasureString($line.text,$font).Width)}
            $graphics.DrawString($line.text,$font,[Drawing.Brushes]::Black,$x,[single]$line.y)
        }
        $graphics.ResetTransform()
        if($Rotated -and $case.angle -eq 90){$bitmap.RotateFlip([Drawing.RotateFlipType]::Rotate90FlipNone)}
        if($Rotated -and $case.angle -eq 270){$bitmap.RotateFlip([Drawing.RotateFlipType]::Rotate270FlipNone)}
        $name=$case.id+'.png';$path=Join-Path $OutputDirectory $name
        $bitmap.Save($path,[Drawing.Imaging.ImageFormat]::Png)
        $record=@{id=$case.id;file=$name;expected=$case.expected;width=$bitmap.Width;height=$bitmap.Height;font=$font.Name;sha256=(Get-FileHash -LiteralPath $path -Algorithm SHA256).Hash.ToLowerInvariant()}
        if($Rotated){$record.rotation=$case.angle}
        $records+=$record
    } finally {$font.Dispose();$graphics.Dispose();$bitmap.Dispose()}
}
$generator='create-ocr-layout-fixtures-v1'
if($Crowded){$generator='create-ocr-layout-fixtures-v2-crowded'}
if($Rotated){$generator='create-ocr-layout-fixtures-v4-quarterturn'}
$metadata=@{generator=$generator;cases=$records}|ConvertTo-Json -Depth 5
[IO.File]::WriteAllText((Join-Path $OutputDirectory 'fixtures.json'),$metadata,[Text.UTF8Encoding]::new($false))

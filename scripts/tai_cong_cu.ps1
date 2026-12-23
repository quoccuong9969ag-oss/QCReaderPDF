# Tải công cụ và model từ nguồn chính thức, kiểm SHA-256, bung vào cong_cu\ và model\.
# Thiếu SHA-256 trong nguon_tai.json: in ra mã và dừng, không dùng file chưa ghim.
$ErrorActionPreference = 'Stop'
$goc = Split-Path $PSScriptRoot -Parent
$tai = Join-Path $goc 'tai_ve'; $cc = Join-Path $goc 'cong_cu'; $md = Join-Path $goc 'model'
New-Item -ItemType Directory -Force $tai, $cc, $md | Out-Null
$thieu = $false
foreach ($n in (Get-Content -Raw -Encoding UTF8 "$PSScriptRoot\nguon_tai.json" | ConvertFrom-Json)) {
  $f = Join-Path $tai $n.ten
  if (-not (Test-Path $f)) {
    & curl.exe -sSL --fail --retry 3 -o "$f.tam" $n.url
    if ($LASTEXITCODE -ne 0) { throw "Tải lỗi: $($n.ten)" }
    Move-Item "$f.tam" $f
  }
  $h = (Get-FileHash -Algorithm SHA256 $f).Hash.ToLower()
  if (-not $n.sha256) { Write-Output "CHUA GHIM $($n.ten) $h"; $thieu = $true; continue }
  if ($h -ne $n.sha256) { throw "SAI SHA-256: $($n.ten) $h" }
  Write-Output "OK $($n.ten)"
}
if ($thieu) { exit 2 }
function Bung($dich, [scriptblock]$lam) {
  if (-not (Test-Path $dich)) { New-Item -ItemType Directory -Force $dich | Out-Null; & $lam }
}
Bung "$cc\7z" { & "$tai\7zr.exe" x "$tai\7z-x64.exe" "-o$cc\7z" -y | Out-Null }
Bung "$cc\tesseract" { & "$cc\7z\7z.exe" x "$tai\tesseract-setup.exe" "-o$cc\tesseract" -y | Out-Null }
Bung "$cc\pdfium" { & "$cc\7z\7z.exe" x "$tai\pdfium.tgz" "-o$cc\pdfium" -y | Out-Null; & "$cc\7z\7z.exe" x "$cc\pdfium\pdfium.tar" "-o$cc\pdfium" -y | Out-Null; Remove-Item "$cc\pdfium\pdfium.tar" }
Bung "$cc\onnxruntime" { & "$cc\7z\7z.exe" x "$tai\onnxruntime.zip" "-o$cc\onnxruntime" -y | Out-Null }
Bung "$cc\uv" { & "$cc\7z\7z.exe" x "$tai\uv.zip" "-o$cc\uv" -y | Out-Null }
Copy-Item "$tai\vie.traineddata" "$md\vie.traineddata" -Force

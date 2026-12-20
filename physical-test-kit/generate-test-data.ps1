param(
  [Parameter(Mandatory=$true)][string]$Path,
  [int]$SizeMiB = 1024
)
$requiredBytes = [int64]$SizeMiB * 1MB
$drive = (Split-Path -Qualifier (Resolve-Path (Split-Path -Parent $Path) -ErrorAction SilentlyContinue))
if (-not $drive) { $drive = "C:" }
$free = (Get-PSDrive ($drive.TrimEnd(':'))).Free
if ($free -lt ($requiredBytes + 512MB)) {
  throw "Insufficient disk space on $drive. Need $([math]::Round(($requiredBytes+512MB)/1GB,2)) GiB, free $([math]::Round($free/1GB,2)) GiB"
}
$buf = New-Object byte[] (4MB)
for ($i = 0; $i -lt 4096; $i++) { $buf[$i] = [byte]($i % 251) }
$fs = [System.IO.File]::Create($Path)
for ($c = 0; $c -lt ($SizeMiB / 4); $c++) {
  $buf[0] = [byte]($c % 256)
  $fs.Write($buf, 0, $buf.Length)
}
$fs.Close()
Write-Host "Created $Path ($SizeMiB MiB)"

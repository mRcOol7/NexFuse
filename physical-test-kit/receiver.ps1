param(
  [Parameter(Mandatory=$true)][string]$DestDir,
  [string]$BindIp = "0.0.0.0",
  [int]$Port = 45870,
  [string]$NexFuseExe = "..\target\release\nexfuse.exe"
)
& $NexFuseExe multipath-receive --dest $DestDir --bind $BindIp --port $Port

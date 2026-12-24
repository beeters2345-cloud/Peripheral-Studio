param([string]$Exe,[string]$Work,[int]$Seconds=22,[string]$Window='1',[string]$Tag)
# Starts one measurement build with its own data folder, samples its process tree, waits for its own exit.
$data = Join-Path $env:TEMP ("sim\data-" + $Tag)
New-Item -ItemType Directory -Force $data | Out-Null
$psi = New-Object Diagnostics.ProcessStartInfo $Exe
$psi.UseShellExecute = $false; $psi.CreateNoWindow = $true
$psi.EnvironmentVariables['PERIPHERAL_STUDIO_DATA'] = $data
$psi.EnvironmentVariables['PS_SIM'] = $Work
$psi.EnvironmentVariables['PS_SIM_SECONDS'] = "$Seconds"
$psi.EnvironmentVariables['PS_SIM_WINDOW'] = $Window
$p = [Diagnostics.Process]::Start($psi)
$p.PriorityClass = 'BelowNormal'
function Tree($id) {
  $all = Get-CimInstance Win32_Process -Property ProcessId,ParentProcessId
  $ids = @($id); $n = 0
  while ($n -ne $ids.Count) { $n = $ids.Count; $ids = @($ids + ($all | Where-Object { $ids -contains $_.ParentProcessId } | ForEach-Object { $_.ProcessId }) | Select-Object -Unique) }
  $ids
}
Start-Sleep 9
$ids = Tree $p.Id
function Cpu { $s = @{}; foreach ($i in $ids) { try { $s[$i] = (Get-Process -Id $i -ErrorAction Stop).TotalProcessorTime.TotalSeconds } catch {} }; $s }
$a = Cpu; $t = Get-Date; Start-Sleep 10; $b = Cpu; $dt = ((Get-Date) - $t).TotalSeconds
$core = ($b[$p.Id] - $a[$p.Id]) / $dt * 100
$web = 0; foreach ($i in $b.Keys) { if ($i -ne $p.Id -and $a.ContainsKey($i)) { $web += ($b[$i] - $a[$i]) } }; $web = $web / $dt * 100
$mc = 0; $mw = 0; foreach ($i in $ids) { try { $m = (Get-Process -Id $i -ErrorAction Stop).PrivateMemorySize64 / 1MB; if ($i -eq $p.Id) { $mc = $m } else { $mw += $m } } catch {} }
if (-not $p.WaitForExit(20000)) { $p.Kill(); "did not exit by itself" }
"{0}: core {1:N1} MB, web view {2:N0} MB ({3} processes); CPU core {4:N2} %, web view {5:N2} % of one processor thread" -f $Tag, $mc, $mw, ($ids.Count - 1), $core, $web
Get-Content (Join-Path $data 'logs\peripheral-studio.log') | Select-String 'startup:|simulation:|ERROR' | Select-Object -Last 20 | ForEach-Object { '   ' + ($_.Line -replace '^\S+ ', '') }

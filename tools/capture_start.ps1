# Starts a privacy-filtered USB control-transfer capture (one UAC prompt).
# Only control transfers of the listed device addresses are written; keystrokes never reach disk.
# Stop it by creating the stop file:  New-Item <out>.stop
param(
    [Parameter(Mandatory)] [string] $Out,           # output .jsonl
    [string] $Interface = '\\.\USBPcap3',
    [int[]] $Devices = @(4, 5)
)
$repo = Split-Path $PSScriptRoot -Parent
$py = Join-Path $repo '.venv\Scripts\python.exe'
$filter = Join-Path $PSScriptRoot 'usb_control_filter.py'
$pcap = Join-Path $env:APPDATA 'Wireshark\extcap\USBPcapCMD.exe'
$stop = "$Out.stop"
Remove-Item $stop -ErrorAction SilentlyContinue
$devs = ($Devices -join ',')
$addrs = ($Devices -join ' ')
# cmd.exe pipes bytes unchanged (PowerShell 5.1 pipes would corrupt the pcap stream)
$cmdline = "/c `"`"$pcap`" -d $Interface --devices $devs -o - | `"$py`" -I `"$filter`" `"$Out`" `"$stop`" $addrs`""
Start-Process cmd.exe -ArgumentList $cmdline -Verb RunAs -WindowStyle Hidden

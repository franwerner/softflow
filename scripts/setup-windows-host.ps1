#Requires -RunAsAdministrator
<#
.SYNOPSIS
  Prepares a Windows host for Softflow: WSL2 + Ubuntu with Docker Engine and sshd (ADR 0008).

.DESCRIPTION
  Idempotent; run it again after the reboot that enabling WSL may require.
  Flow: docs/flows/setup-windows-host.md

.EXAMPLE
  .\setup-windows-host.ps1 -LinuxUser alice -PublicKeyFile .\other-host.pub
#>
param(
    # Linux user created in the distro; use the same name as on the other hosts (ADR 0006).
    [Parameter(Mandatory)] [string]$LinuxUser,
    # Public key of the host that will send stacks (added to authorized_keys).
    [string]$PublicKeyFile,
    [string]$Distro = 'Ubuntu',
    [int]$SshPort = 2222,
    # Who may reach sshd: the LAN and Tailscale by default.
    [string[]]$RemoteAddresses = @('192.168.0.0/16', '100.64.0.0/10')
)
$ErrorActionPreference = 'Stop'
$env:WSL_UTF8 = '1'
# Files live outside AppData: MSIX-packaged tools virtualize writes there.
$work = Join-Path $env:USERPROFILE '.softflow'
New-Item -ItemType Directory -Force $work | Out-Null

function Step($text) { Write-Host "==> $text" -ForegroundColor Cyan }
function To-WslPath($path) {
    $full = (Resolve-Path $path).Path
    '/mnt/' + $full.Substring(0, 1).ToLower() + ($full.Substring(2) -replace '\\', '/')
}

Step 'WSL2'
wsl.exe --status *> $null
if ($LASTEXITCODE -ne 0) {
    wsl.exe --install --no-distribution
    Write-Host 'WSL was enabled. Reboot Windows and run this script again.' -ForegroundColor Yellow
    exit 0
}

Step '.wslconfig (mirrored networking)'
$wslconfig = Join-Path $env:USERPROFILE '.wslconfig'
if (-not (Test-Path $wslconfig) -or -not (Select-String -Path $wslconfig -Pattern 'networkingMode\s*=\s*mirrored' -Quiet)) {
    if (Test-Path $wslconfig) { Copy-Item $wslconfig "$wslconfig.bak.softflow" }
    Add-Content -Path $wslconfig -Value "`n[wsl2]`nnetworkingMode=mirrored"
}

Step "Distro $Distro"
$distros = (wsl.exe -l -q) | ForEach-Object { $_.Trim() } | Where-Object { $_ }
if ($distros -notcontains $Distro) {
    wsl.exe --install -d $Distro --no-launch --web-download
}

Step 'Configure the distro (base stage)'
$setup = Join-Path $work 'setup-wsl-ubuntu.sh'
Copy-Item (Join-Path $PSScriptRoot 'setup-wsl-ubuntu.sh') $setup -Force
$setupWsl = To-WslPath $setup
wsl.exe -d $Distro -u root -- bash -c "sed -i 's/\r$//' '$setupWsl' && bash '$setupWsl' '$LinuxUser' base"
wsl.exe --terminate $Distro | Out-Null

Step 'Configure the distro (services stage)'
wsl.exe -d $Distro -u root -- bash $setupWsl $LinuxUser services

if ($PublicKeyFile) {
    Step 'Authorize the public key'
    $key = (Get-Content $PublicKeyFile -Raw).Trim()
    $keyFile = Join-Path $work 'authorized.pub'
    [IO.File]::WriteAllText($keyFile, "$key`n")
    $keyWsl = To-WslPath $keyFile
    $script = "f=/home/$LinuxUser/.ssh/authorized_keys; k=`$(tr -d '\r' < '$keyWsl'); touch `$f; grep -qxF `"`$k`" `$f || echo `"`$k`" >> `$f; chown ${LinuxUser}: `$f; chmod 600 `$f"
    wsl.exe -d $Distro -u root -- bash -c $script
}

Step "Firewall rules for port $SshPort"
$name = "Softflow WSL SSH $SshPort"
try { Get-NetFirewallRule -DisplayName $name -ErrorAction Stop | Remove-NetFirewallRule } catch {}
New-NetFirewallRule -DisplayName $name -Direction Inbound -Action Allow -Protocol TCP `
    -LocalPort $SshPort -RemoteAddress $RemoteAddresses -Profile Any | Out-Null
$wslVmCreator = '{40E0AC32-46A5-438A-A0B2-2B479E8F2E90}'
try { Get-NetFirewallHyperVRule -Name 'SoftflowWslSsh' -ErrorAction Stop | Remove-NetFirewallHyperVRule } catch {}
New-NetFirewallHyperVRule -Name 'SoftflowWslSsh' -DisplayName $name -Direction Inbound -Action Allow `
    -VMCreatorId $wslVmCreator -Protocol TCP -LocalPorts $SshPort -RemoteAddresses $RemoteAddresses | Out-Null

Step 'Keepalive task (keeps the distro running)'
$vbs = Join-Path $work 'wsl-keepalive.vbs'
@"
' Softflow: keeps the $Distro WSL distro (sshd + dockerd) running. Restarts WSL if it exits.
Set sh = CreateObject("WScript.Shell")
Do
  sh.Run "wsl.exe -d $Distro --exec sleep infinity", 0, True
  WScript.Sleep 5000
Loop
"@ | Set-Content -Path $vbs -Encoding ASCII
$user = "$env:USERDOMAIN\$env:USERNAME"
$action = New-ScheduledTaskAction -Execute 'wscript.exe' -Argument "`"$vbs`""
$trigger = New-ScheduledTaskTrigger -AtLogOn -User $user
$settings = New-ScheduledTaskSettingsSet -AllowStartIfOnBatteries -DontStopIfGoingOnBatteries `
    -ExecutionTimeLimit ([TimeSpan]::Zero) -MultipleInstances IgnoreNew
Register-ScheduledTask -TaskName 'Softflow WSL keepalive' -Action $action -Trigger $trigger `
    -Settings $settings -User $user -Description 'Softflow: keeps the WSL distro running' -Force | Out-Null

Step 'Restart WSL so the Hyper-V firewall rule applies'
wsl.exe --shutdown
Start-ScheduledTask -TaskName 'Softflow WSL keepalive'
Start-Sleep -Seconds 8
wsl.exe -l -v

Write-Host @"

Done. On the host that sends stacks:
  1. ~/.ssh/config:  Host <name>  HostName <this host's IP>  Port $SshPort  User $LinuxUser
  2. docker context create <name> --docker host=ssh://<name>
  3. copy a static sf to <name>:~/.cargo/bin/sf and add <name> to softflow.toml
See docs/flows/setup-windows-host.md.
"@ -ForegroundColor Green

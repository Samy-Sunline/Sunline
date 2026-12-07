# Sunline: sets a page file big enough for long sessions. Started elevated by Sunline (Windows asks first).
# RAM + page file maximum of at least 80 GB (page file at least 32 GB), on the system drive when it has
# room, else on the fixed drive with the most free space. A restart applies it.
$ErrorActionPreference = 'Stop'
$log = Join-Path (Split-Path $PSScriptRoot -Parent) 'logs\pagefile-fix.txt'
$out = @()
try {
    $cs = Get-CimInstance Win32_ComputerSystem
    $ram = [math]::Round($cs.TotalPhysicalMemory / 1GB)
    $maxGb = [math]::Max(80 - $ram, 32)
    $drives = Get-CimInstance Win32_LogicalDisk -Filter 'DriveType=3' | Sort-Object FreeSpace -Descending
    $system = $env:SystemDrive
    $sys = $drives | Where-Object { $_.DeviceID -eq $system }
    $pick = if ($sys -and $sys.FreeSpace / 1GB -ge $maxGb + 10) { $sys } else { $drives | Select-Object -First 1 }
    $freeGb = [math]::Floor($pick.FreeSpace / 1GB)
    if ($freeGb - 10 -lt $maxGb) { $maxGb = [math]::Max($freeGb - 10, 16) }
    $initGb = [math]::Min(16, $maxGb)
    $name = "$($pick.DeviceID)\pagefile.sys"

    Set-CimInstance -InputObject $cs -Property @{ AutomaticManagedPagefile = $false }
    Get-CimInstance Win32_PageFileSetting | Remove-CimInstance
    $pf = New-CimInstance -ClassName Win32_PageFileSetting -Property @{ Name = $name }
    Set-CimInstance -InputObject $pf -Property @{ InitialSize = [uint32]($initGb * 1024); MaximumSize = [uint32]($maxGb * 1024) }

    $out += "RAM $ram GB; page file $name from $initGb GB up to $maxGb GB; most memory after a restart about $($ram + $maxGb) GB."
    $out += "Restart the PC to apply. / أعد تشغيل الجهاز عشان يتطبق التغيير."
} catch {
    $out += "Failed / فشل: $($_.Exception.Message)"
}
$out | Set-Content -Encoding UTF8 $log
$out | ForEach-Object { Write-Host $_ }
Read-Host 'Enter'

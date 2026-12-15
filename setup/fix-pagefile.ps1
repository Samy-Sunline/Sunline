# Sunline: sets a page file big enough for long sessions. Started elevated by Sunline (Windows asks first).
# RAM + page file maximum of at least 80 GB (page file at least 32 GB): on the system drive when it has
# room, the rest on the other fixed drives (most free space first). A restart applies it.
$ErrorActionPreference = 'Stop'
$log = Join-Path (Split-Path $PSScriptRoot -Parent) 'logs\pagefile-fix.txt'
$out = @()
try {
    $cs = Get-CimInstance Win32_ComputerSystem
    $ram = [math]::Round($cs.TotalPhysicalMemory / 1GB)
    $want = [math]::Max(80 - $ram, 32)
    # The system drive first when it has room, then the others by free space: when one drive has
    # not room for all of it, the rest goes on the next (Windows uses every page file it has).
    $drives = @(Get-CimInstance Win32_LogicalDisk -Filter 'DriveType=3' | Sort-Object FreeSpace -Descending)
    $system = $env:SystemDrive
    $order = @($drives | Where-Object { $_.DeviceID -eq $system }) + @($drives | Where-Object { $_.DeviceID -ne $system })
    $plan = @()
    $left = $want
    foreach ($d in $order) {
        if ($left -le 0) { break }
        $room = [math]::Floor($d.FreeSpace / 1GB) - 10
        if ($room -lt 4) { continue }
        $take = [math]::Min($room, $left)
        $plan += [pscustomobject]@{ Name = "$($d.DeviceID)\pagefile.sys"; Max = $take }
        $left -= $take
    }
    if (-not $plan) { throw 'No drive has 14 GB free for a page file.' }

    Set-CimInstance -InputObject $cs -Property @{ AutomaticManagedPagefile = $false }
    Get-CimInstance Win32_PageFileSetting | Remove-CimInstance
    $total = 0
    foreach ($p in $plan) {
        $init = [math]::Min(16, $p.Max)
        $pf = New-CimInstance -ClassName Win32_PageFileSetting -Property @{ Name = $p.Name }
        Set-CimInstance -InputObject $pf -Property @{ InitialSize = [uint32]($init * 1024); MaximumSize = [uint32]($p.Max * 1024) }
        $out += "Page file $($p.Name) from $init GB up to $($p.Max) GB."
        $total += $p.Max
    }
    $out += "RAM $ram GB; most memory after a restart about $($ram + $total) GB."
    if ($left -gt 0) {
        $out += "Short of $left GB: free some space on a drive and run this again. / ناقص $left غيغابايت: فضّي مساحة في أي قرص وشغّل الإصلاح مرة ثانية."
    }
    $out += "Restart the PC to apply. / أعد تشغيل الجهاز عشان يتطبق التغيير."
} catch {
    $out += "Failed / فشل: $($_.Exception.Message)"
}
$out | Set-Content -Encoding UTF8 $log
$out | ForEach-Object { Write-Host $_ }
Read-Host 'Enter'

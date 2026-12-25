<#
.SYNOPSIS
  Reproducible Windows installer smoke test for Зато Перевели Studio.

.DESCRIPTION
  Installs the NSIS package per-user, verifies x64 payload and WebView2,
  launches the app twice, uninstalls it and checks that no installation
  leftovers remain. Must be run on a real Windows 10/11 x64 machine.

  By default the script refuses to run when the product is already installed,
  so it cannot damage an existing installation.

.EXAMPLE
  powershell -ExecutionPolicy Bypass -File scripts/windows-smoke-test.ps1 `
    -Installer .\releases\zato-pereveli-studio_1.0.0_x64-setup.exe `
    -ExpectedVersion 1.0.0
#>
[CmdletBinding()]
param(
  [Parameter(Mandatory = $true)][string]$Installer,
  [Parameter(Mandatory = $true)][string]$ExpectedVersion,
  [switch]$AllowExisting,
  [switch]$KeepInstalled,
  [string]$ReportPath = "windows-smoke-report.json"
)

$ErrorActionPreference = "Stop"
$results = New-Object System.Collections.Generic.List[object]

function Add-Result([string]$Name, [string]$Status, [string]$Detail = "") {
  $results.Add([pscustomobject]@{ check = $Name; status = $Status; detail = $Detail })
  Write-Host ("[{0}] {1} {2}" -f $Status, $Name, $Detail)
}

function Get-PeMachine([string]$Path) {
  $bytes = [System.IO.File]::ReadAllBytes($Path)
  $peOffset = [BitConverter]::ToInt32($bytes, 0x3C)
  if ([Text.Encoding]::ASCII.GetString($bytes, $peOffset, 4) -ne "PE`0`0") {
    return "not-pe"
  }
  $machine = [BitConverter]::ToUInt16($bytes, $peOffset + 4)
  switch ($machine) {
    0x8664 { return "x86-64" }
    0x14C { return "i386" }
    0xAA64 { return "arm64" }
    default { return ("0x{0:X}" -f $machine) }
  }
}

function Get-UninstallEntries {
  $roots = @(
    "HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\*",
    "HKLM:\Software\Microsoft\Windows\CurrentVersion\Uninstall\*",
    "HKLM:\Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall\*"
  )
  $entries = @()
  foreach ($root in $roots) {
    $entries += Get-ItemProperty $root -ErrorAction SilentlyContinue |
      Where-Object { $_.DisplayName -like "*Зато Перевели*" -or $_.DisplayName -like "*Zato Pereveli*" }
  }
  return $entries
}

function Find-InstallDir($Entries) {
  foreach ($entry in $Entries) {
    if ($entry.InstallLocation -and (Test-Path $entry.InstallLocation)) {
      return $entry.InstallLocation
    }
  }
  $candidates = @(
    (Join-Path $env:LOCALAPPDATA "Zato Pereveli Studio"),
    (Join-Path $env:LOCALAPPDATA "Programs\Zato Pereveli Studio"),
    (Join-Path $env:ProgramFiles "Zato Pereveli Studio")
  )
  foreach ($candidate in $candidates) {
    if (Test-Path $candidate) { return $candidate }
  }
  return $null
}

$installerPath = (Resolve-Path $Installer).Path
if (-not (Test-Path $installerPath)) {
  throw "Установщик не найден: $installerPath"
}

Add-Result "installer.exists" "PASS" $installerPath
$stubMachine = Get-PeMachine $installerPath
if ($stubMachine -eq "i386") {
  Add-Result "installer.stub_arch" "PASS" "NSIS stub i386 (ожидаемо)"
} else {
  Add-Result "installer.stub_arch" "FAIL" "неожиданная архитектура stub: $stubMachine"
}

$existing = Get-UninstallEntries
if ($existing.Count -gt 0 -and -not $AllowExisting) {
  Add-Result "install.no_conflict" "FAIL" "продукт уже установлен; используйте -AllowExisting"
  $results | ConvertTo-Json -Depth 4 | Set-Content -Encoding UTF8 $ReportPath
  exit 1
}
Add-Result "install.no_conflict" "PASS" "существующих установок не найдено"

$webview = @(
  "HKLM:\SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}",
  "HKLM:\SOFTWARE\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}",
  "HKCU:\SOFTWARE\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}"
) | Where-Object { Test-Path $_ }
if ($webview.Count -gt 0) {
  Add-Result "webview2.runtime" "PASS" "WebView2 Runtime найден в реестре"
} else {
  Add-Result "webview2.runtime" "BLOCKED" "WebView2 Runtime не найден до установки"
}

Add-Result "install.start" "PASS" "тихая установка /S"
$install = Start-Process -FilePath $installerPath -ArgumentList "/S" -Wait -PassThru
if ($install.ExitCode -ne 0) {
  Add-Result "install.exit_code" "FAIL" "код $($install.ExitCode)"
  $results | ConvertTo-Json -Depth 4 | Set-Content -Encoding UTF8 $ReportPath
  exit 1
}
Add-Result "install.exit_code" "PASS" "0"

$entries = Get-UninstallEntries
$installDir = Find-InstallDir $entries
if (-not $installDir) {
  Add-Result "install.directory" "FAIL" "каталог установки не найден"
  $results | ConvertTo-Json -Depth 4 | Set-Content -Encoding UTF8 $ReportPath
  exit 1
}
Add-Result "install.directory" "PASS" $installDir

if ($installDir.StartsWith($env:ProgramFiles, [StringComparison]::OrdinalIgnoreCase)) {
  Add-Result "install.per_user" "FAIL" "приложение установлено в Program Files"
} else {
  Add-Result "install.per_user" "PASS" "установка вне Program Files"
}

$exe = Get-ChildItem -Path $installDir -Filter "*.exe" |
  Where-Object { $_.Name -notlike "*uninstall*" } |
  Sort-Object Length -Descending | Select-Object -First 1
if (-not $exe) {
  Add-Result "install.executable" "FAIL" "исполняемый файл не найден"
  $results | ConvertTo-Json -Depth 4 | Set-Content -Encoding UTF8 $ReportPath
  exit 1
}
Add-Result "install.executable" "PASS" $exe.FullName
$payloadArch = Get-PeMachine $exe.FullName
if ($payloadArch -eq "x86-64") {
  Add-Result "install.architecture" "PASS" "x86-64"
} else {
  Add-Result "install.architecture" "FAIL" $payloadArch
}
$fileVersion = (Get-Item $exe.FullName).VersionInfo.FileVersion
if ($fileVersion -and $fileVersion.StartsWith($ExpectedVersion)) {
  Add-Result "install.version" "PASS" $fileVersion
} else {
  Add-Result "install.version" "FAIL" "ожидалась $ExpectedVersion, получено $fileVersion"
}
$signature = Get-AuthenticodeSignature $exe.FullName
Add-Result "install.authenticode" "INFO" $signature.Status.ToString()

$dataDir = Join-Path $env:APPDATA "zato-pereveli-studio"
$existedBefore = Test-Path $dataDir

for ($run = 1; $run -le 2; $run++) {
  $process = Start-Process -FilePath $exe.FullName -PassThru
  Start-Sleep -Seconds 10
  $process.Refresh()
  if ($process.HasExited) {
    Add-Result "launch.run_$run" "FAIL" "процесс завершился с кодом $($process.ExitCode)"
  } else {
    Add-Result "launch.run_$run" "PASS" "окно запущено, PID $($process.Id)"
    Stop-Process -Id $process.Id -Force
    Start-Sleep -Seconds 2
  }
}

if (Test-Path $dataDir) {
  Add-Result "data.directory" "PASS" $dataDir
} elseif ($existedBefore) {
  Add-Result "data.directory" "PASS" "каталог существовал до запуска"
} else {
  Add-Result "data.directory" "BLOCKED" "каталог появится после первого автосохранения (3 минуты)"
}

if (-not $KeepInstalled) {
  $uninstaller = Get-ChildItem -Path $installDir -Filter "*uninstall*.exe" | Select-Object -First 1
  if (-not $uninstaller) {
    Add-Result "uninstall.executable" "FAIL" "деинсталлятор не найден"
  } else {
    Add-Result "uninstall.start" "PASS" $uninstaller.FullName
    $uninstall = Start-Process -FilePath $uninstaller.FullName -ArgumentList "/S" -Wait -PassThru
    Start-Sleep -Seconds 5
    if (Test-Path $installDir) {
      Add-Result "uninstall.directory_removed" "FAIL" "каталог остался: $installDir"
    } else {
      Add-Result "uninstall.directory_removed" "PASS" ""
    }
    if ((Get-UninstallEntries).Count -eq 0) {
      Add-Result "uninstall.registry_removed" "PASS" ""
    } else {
      Add-Result "uninstall.registry_removed" "FAIL" "запись Uninstall осталась"
    }
  }
} else {
  Add-Result "uninstall.skipped" "INFO" "-KeepInstalled"
}

$results | ConvertTo-Json -Depth 4 | Set-Content -Encoding UTF8 $ReportPath
Write-Host "Отчёт: $ReportPath"
$failed = @($results | Where-Object { $_.status -eq "FAIL" })
if ($failed.Count -gt 0) { exit 1 }
exit 0

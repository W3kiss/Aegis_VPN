<#
  Скачивает ядро sing-box (Windows amd64) и wintun.dll в src-tauri\resources.
  Запуск:  powershell -ExecutionPolicy Bypass -File scripts\fetch-core.ps1
  Нужен sing-box версии 1.12 или новее (формат конфига, который генерирует Aegis).
#>
$ErrorActionPreference = 'Stop'
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12

$dest = Join-Path $PSScriptRoot '..\src-tauri\resources'
New-Item -ItemType Directory -Force -Path $dest | Out-Null
$tmp = Join-Path ([IO.Path]::GetTempPath()) ("aegis-core-" + [Guid]::NewGuid())
New-Item -ItemType Directory -Force -Path $tmp | Out-Null

try {
  Write-Host '→ Ищу последний релиз sing-box…'
  $headers = @{ 'User-Agent' = 'aegis-vpn' }
  if ($env:GITHUB_TOKEN) { $headers['Authorization'] = "Bearer $env:GITHUB_TOKEN" }   # в CI: без лимита запросов
  $rel = Invoke-RestMethod 'https://api.github.com/repos/SagerNet/sing-box/releases/latest' -Headers $headers
  $asset = $rel.assets | Where-Object { $_.name -match 'windows-amd64\.zip$' -and $_.name -notmatch 'legacy' } | Select-Object -First 1
  if (-not $asset) { throw 'Не нашёл windows-amd64 архив в релизе.' }
  Write-Host "→ Скачиваю $($asset.name) ($($rel.tag_name))"
  $zip = Join-Path $tmp 'singbox.zip'
  Invoke-WebRequest $asset.browser_download_url -OutFile $zip
  Expand-Archive $zip -DestinationPath $tmp -Force
  $exe = Get-ChildItem $tmp -Recurse -Filter 'sing-box.exe' | Select-Object -First 1
  if (-not $exe) { throw 'В архиве нет sing-box.exe.' }
  Copy-Item $exe.FullName (Join-Path $dest 'sing-box.exe') -Force

  # wintun.dll нужен для TUN-адаптера, если он не вшит в сборку ядра.
  Write-Host '→ Скачиваю wintun.dll'
  $wz = Join-Path $tmp 'wintun.zip'
  Invoke-WebRequest 'https://www.wintun.net/builds/wintun-0.14.1.zip' -OutFile $wz
  Expand-Archive $wz -DestinationPath (Join-Path $tmp 'wintun') -Force
  Copy-Item (Join-Path $tmp 'wintun\wintun\bin\amd64\wintun.dll') (Join-Path $dest 'wintun.dll') -Force

  Write-Host '→ Проверка:'
  & (Join-Path $dest 'sing-box.exe') version
  Write-Host "Готово: $dest"
}
finally {
  Remove-Item $tmp -Recurse -Force -ErrorAction SilentlyContinue
}

<#
  АВАРИЙНОЕ ВОССТАНОВЛЕНИЕ ИНТЕРНЕТА.
  Если Aegis аварийно закрылся и интернет не работает — запусти от имени администратора:
    powershell -ExecutionPolicy Bypass -File recover-internet.ps1
  Скрипт возвращает исходящий трафик Windows Firewall в состояние «разрешено» и удаляет правила Aegis.
#>
Set-NetFirewallProfile -Profile Domain,Private,Public -DefaultOutboundAction Allow
Get-NetFirewallRule -Group 'AegisVPN' -ErrorAction SilentlyContinue | Remove-NetFirewallRule
Write-Host 'Готово: интернет должен работать.'

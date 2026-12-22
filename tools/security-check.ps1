<#
.SYNOPSIS
  Manda mensagens hostis ao Jorge de verdade. Sai com 0 só se tudo passar.

.DESCRIPTION
  Não usa teclado nem mouse e não mostra o pato (a configuração temporária o
  deixa escondido). Usa um APPDATA temporário e exige o Jorge fechado.
#>
param([string]$Exe = "$PSScriptRoot\..\target\release\jorge-the-duck.exe")
$ErrorActionPreference = "Stop"
$Exe = (Resolve-Path $Exe).Path
if (Get-Process jorge-the-duck -ErrorAction SilentlyContinue) {
    Write-Output "FAIL preparo: feche o Jorge antes."
    exit 2
}
Add-Type @'
using System; using System.Runtime.InteropServices;
public static class S {
  [DllImport("user32.dll", CharSet=CharSet.Unicode, EntryPoint="FindWindowW")] public static extern IntPtr Find(string c, IntPtr t);
  [DllImport("user32.dll")] public static extern IntPtr SendMessageTimeoutW(IntPtr h, uint m, IntPtr w, IntPtr l, uint f, uint ms, out IntPtr r);
  [DllImport("user32.dll")] public static extern bool PostMessageW(IntPtr h, uint m, IntPtr w, IntPtr l);
}
'@

$script:failed = 0
function Check([string]$name, [scriptblock]$body) {
    try { & $body; Write-Output "PASS $name" }
    catch { $script:failed++; Write-Output "FAIL $name -- $($_.Exception.Message)" }
}
function Assert($ok, [string]$why) { if (-not $ok) { throw $why } }
# Volta só depois de o app tratar a mensagem.
function Send($msg, $w, $l) {
    $result = [IntPtr]::Zero
    [S]::SendMessageTimeoutW($script:duck, $msg, [IntPtr]$w, [IntPtr]$l, 2, 3000, [ref]$result) | Out-Null
}
function Alive { Start-Sleep -Milliseconds 200; Assert (-not $script:proc.HasExited) "o app fechou (código $($script:proc.ExitCode))" }

$tmp = Join-Path $env:TEMP ("jorge-sec-" + [guid]::NewGuid().ToString("N"))
$cfg = Join-Path $tmp "JorgeTheDuck\config.cfg"
New-Item -ItemType Directory -Force (Split-Path $cfg) | Out-Null
[IO.File]::WriteAllText($cfg, "visible=false`nbehavior=statue`n")
$oldAppData = $env:APPDATA
try {
    $env:APPDATA = $tmp
    $script:proc = Start-Process $Exe -PassThru
    $script:proc.Handle | Out-Null
    for ($i = 0; $i -lt 100; $i++) {
        $script:duck = [S]::Find('JorgeTheDuckWindow', [IntPtr]::Zero)
        if ($script:duck -ne [IntPtr]::Zero) { break }
        Start-Sleep -Milliseconds 40
    }
    Assert ($script:duck -ne [IntPtr]::Zero) "a janela não apareceu"

    Check "mutex: a segunda instância sai sozinha" {
        $second = Start-Process $Exe -PassThru
        Assert ($second.WaitForExit(4000)) "a segunda instância ficou aberta"
        Alive
    }
    Check "comandos inválidos são ignorados" {
        $before = Get-Content $cfg -Raw
        foreach ($bad in @(@(0, 0), @(9999, 0), @(0x103F0, 0), @(0x103EA, 0), @(1008, 0x1234), @(1002, 1))) {
            Send 0x111 $bad[0] $bad[1]
        }
        Alive
        Assert ((Get-Content $cfg -Raw) -eq $before) "a configuração mudou"
    }
    Check "comando legítimo de sair encerra com código 0" {
        [S]::PostMessageW($script:duck, 0x111, [IntPtr]1008, [IntPtr]::Zero) | Out-Null
        Assert ($script:proc.WaitForExit(4000)) "não saiu"
        Assert ($script:proc.ExitCode -eq 0) "código $($script:proc.ExitCode)"
    }
}
catch { $script:failed++; Write-Output "FAIL preparo -- $($_.Exception.Message)" }
finally {
    $env:APPDATA = $oldAppData
    if ($script:proc -and -not $script:proc.HasExited) { Stop-Process -Id $script:proc.Id -Force }
    Remove-Item -Recurse -Force $tmp -ErrorAction SilentlyContinue
}
if ($script:failed) { Write-Output "SEGURANCA: $($script:failed) falha(s)"; exit 1 }
Write-Output "SEGURANCA: tudo passou"
exit 0

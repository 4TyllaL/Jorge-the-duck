<#
.SYNOPSIS
  Manda mensagens hostis ao Jorge de verdade. Sai com 0 só se tudo passar.

.DESCRIPTION
  Não usa teclado nem mouse e não mostra o pato (a configuração temporária o
  deixa escondido). Usa um APPDATA temporário e uma chave de Registro isolada
  no lugar da chave Run, e exige o Jorge fechado.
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

. "$PSScriptRoot\test-registry.ps1"
function Start-Jorge {
    $script:proc = Start-Process $Exe -PassThru -WindowStyle Hidden
    $script:proc.Handle | Out-Null
    for ($i = 0; $i -lt 100; $i++) {
        $script:duck = [S]::Find('JorgeTheDuckWindow', [IntPtr]::Zero)
        if ($script:duck -ne [IntPtr]::Zero) { return }
        Start-Sleep -Milliseconds 40
    }
    throw "a janela não apareceu"
}
function Stop-Jorge {
    [S]::PostMessageW($script:duck, 0x111, [IntPtr]1008, [IntPtr]::Zero) | Out-Null
    Assert ($script:proc.WaitForExit(4000)) "não saiu"
}
$neighbour = '"C:\Outro Programa\outro.exe" --silent'
function Neighbour-Intact { Assert ((Get-TestValue 'OutroApp') -ceq $neighbour) "a entrada de outro programa mudou" }

$tmp = Join-Path $env:TEMP ("jorge-sec-" + [guid]::NewGuid().ToString("N"))
$cfg = Join-Path $tmp "JorgeTheDuck\config.cfg"
New-Item -ItemType Directory -Force (Split-Path $cfg) | Out-Null
[IO.File]::WriteAllText($cfg, "visible=false`nbehavior=statue`n")
$oldAppData = $env:APPDATA
try {
    $env:APPDATA = $tmp
    Enter-TestRegistry $Exe
    Set-TestValue 'OutroApp' $neighbour
    Set-TestValue 'DuckDebugging' '"C:\antigo\DuckDebugging.exe"'
    Start-Jorge

    Check "startup: a entrada antiga DuckDebugging é migrada" {
        Assert ((Get-TestValue 'JorgeTheDuck') -ceq "`"$Exe`"") "valor: $(Get-TestValue 'JorgeTheDuck')"
        Assert ($null -eq (Get-TestValue 'DuckDebugging')) "a entrada antiga ficou"
        Neighbour-Intact
    }
    Check "startup: o comando do app desliga e religa só a própria entrada" {
        Send 0x111 1006 0
        Assert ($null -eq (Get-TestValue 'JorgeTheDuck')) "não desligou"
        Send 0x111 1006 0
        Assert ((Get-TestValue 'JorgeTheDuck') -ceq "`"$Exe`"") "não religou"
        Neighbour-Intact
    }

    Check "mutex: a segunda instância sai sozinha" {
        $second = Start-Process $Exe -PassThru -WindowStyle Hidden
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
    Check "startup: ao abrir, um comando quebrado é reparado" {
        Set-TestValue 'JorgeTheDuck' 'C:\apagado com espaco\jorge.exe'
        Start-Jorge
        Assert ((Get-TestValue 'JorgeTheDuck') -ceq "`"$Exe`"") "valor: $(Get-TestValue 'JorgeTheDuck')"
        Neighbour-Intact
        Stop-Jorge
    }
    Check "startup: ao abrir, um comando válido com argumentos fica como está" {
        $valid = "`"$Exe`" --qualquer"
        Set-TestValue 'JorgeTheDuck' $valid
        Start-Jorge
        Assert ((Get-TestValue 'JorgeTheDuck') -ceq $valid) "valor: $(Get-TestValue 'JorgeTheDuck')"
        Stop-Jorge
    }
}
catch { $script:failed++; Write-Output "FAIL preparo -- $($_.Exception.Message)" }
finally {
    $env:APPDATA = $oldAppData
    if ($script:proc -and -not $script:proc.HasExited) { Stop-Process -Id $script:proc.Id -Force }
    $cleanupTarget = [IO.Path]::GetFullPath($tmp)
    $cleanupParent = [IO.Path]::GetFullPath($env:TEMP).TrimEnd('\')
    if ((Split-Path $cleanupTarget -Parent) -ne $cleanupParent -or (Split-Path $cleanupTarget -Leaf) -notmatch '^jorge-sec-[0-9a-f]{32}$') { throw 'diretório de limpeza inválido' }
    Remove-Item -LiteralPath $cleanupTarget -Recurse -Force -ErrorAction SilentlyContinue
    if (Exit-TestRegistry) { Write-Output "PASS a sua entrada de inicialização não mudou" }
    else { $script:failed++; Write-Output "FAIL a sua entrada de inicialização mudou durante o teste" }
}
if ($script:failed) { Write-Output "SEGURANCA: $($script:failed) falha(s)"; exit 1 }
Write-Output "SEGURANCA: tudo passou"
exit 0

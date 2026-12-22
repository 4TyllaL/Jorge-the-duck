# Isola a inicialização automática dos scripts que abrem o Jorge de verdade.
# O app troca a chave Run pela chave de JORGE_TEST_RUN_KEY, que só pode ser uma
# "Software\JorgeTheDuckTeste-...". A sua chave Run é apenas lida, para conferir.

$script:RealRunKey = 'Software\Microsoft\Windows\CurrentVersion\Run'

# Entradas do Jorge na chave Run de verdade (tipo e texto), só leitura.
function Get-RealJorgeEntry {
    $key = [Microsoft.Win32.Registry]::CurrentUser.OpenSubKey($script:RealRunKey)
    if (-not $key) { return 'sem chave Run' }
    try {
        ('JorgeTheDuck', 'DuckDebugging' | ForEach-Object {
            if ($key.GetValueNames() -contains $_) { "$_=$($key.GetValueKind($_)):$($key.GetValue($_, $null, 'DoNotExpandEnvironmentNames'))" } else { "$_=ausente" }
        }) -join '; '
    } finally { $key.Close() }
}

function Enter-TestRegistry([string]$Exe) {
    # Um executável antigo ignoraria a variável e mexeria na chave de verdade.
    $bytes = [Text.Encoding]::ASCII.GetString([IO.File]::ReadAllBytes($Exe))
    if (-not $bytes.Contains('JORGE_TEST_RUN_KEY')) { throw "executável sem isolamento do Registro (recompile): $Exe" }
    $script:RealEntryBefore = Get-RealJorgeEntry
    $script:PreviousTestKey = $env:JORGE_TEST_RUN_KEY
    $script:TestRunKey = "Software\JorgeTheDuckTeste-$PID"
    [Microsoft.Win32.Registry]::CurrentUser.CreateSubKey($script:TestRunKey).Close()
    $env:JORGE_TEST_RUN_KEY = $script:TestRunKey
}

function Set-TestValue($name, $text) {
    $key = [Microsoft.Win32.Registry]::CurrentUser.OpenSubKey($script:TestRunKey, $true)
    try { $key.SetValue($name, $text, 'String') } finally { $key.Close() }
}

function Get-TestValue($name) {
    $key = [Microsoft.Win32.Registry]::CurrentUser.OpenSubKey($script:TestRunKey)
    try { $key.GetValue($name) } finally { $key.Close() }
}

# Apaga a chave de teste e devolve $true se a entrada de verdade não mudou.
function Exit-TestRegistry {
    if (-not $script:TestRunKey) { return $true }
    $env:JORGE_TEST_RUN_KEY = $script:PreviousTestKey
    [Microsoft.Win32.Registry]::CurrentUser.DeleteSubKeyTree($script:TestRunKey, $false)
    $script:TestRunKey = $null
    (Get-RealJorgeEntry) -ceq $script:RealEntryBefore
}

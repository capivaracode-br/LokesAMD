# Faz o zip de uma versao, do comeco ao fim: compila o jogo e o launcher, monta o pacote numa pasta nova, confere e
# compacta. O compilador grava nos exes o caminho dos arquivos de codigo, que diz o nome do usuario do Windows:
# aqui eles saem sem isso, e se o nome sobrar em qualquer arquivo o zip nao e feito.
#
#   powershell -ExecutionPolicy Bypass -File pacote\lancar.ps1 -Versao 1.1 -Base "$HOME\Larp-AMD-v124"
#
# -Base: um pacote que ja funciona, de onde vem as DLLs. Nada dele e alterado.
# -Saida: onde ficam a pasta e o zip (padrao: Downloads\Lokes-lancamento).
param(
    [Parameter(Mandatory)][string]$Versao,
    [Parameter(Mandatory)][string]$Base,
    [string]$Saida = (Join-Path $HOME 'Downloads\Lokes-lancamento')
)
$ErrorActionPreference = 'Stop'
$raiz = Split-Path -Parent $PSScriptRoot
$nome = "Lokes-$Versao"
$pasta = Join-Path $Saida $nome
$zip = Join-Path $Saida "$nome.zip"
foreach ($p in $pasta, $zip) { if (Test-Path -LiteralPath $p) { throw "ja existe ${p}: apague ou mude de lugar e rode de novo" } }

# Compila por um atalho de pasta fora do perfil do usuario, e troca o caminho das bibliotecas do cargo.
$atalho = Join-Path $env:PUBLIC ('lokes-fonte-' + [guid]::NewGuid().ToString('N').Substring(0, 6))
New-Item -ItemType Junction -Path $atalho -Target $raiz | Out-Null
$antes = $env:CARGO_ENCODED_RUSTFLAGS
try {
    $cargo = if ($env:CARGO_HOME) { $env:CARGO_HOME } else { Join-Path $HOME '.cargo' }
    # (Esta variavel toma o lugar das opcoes de .cargo\config.toml: o target-cpu de la vai junto.)
    $env:CARGO_ENCODED_RUSTFLAGS = @('-Ctarget-cpu=x86-64-v3', "--remap-path-prefix=$cargo=cargo", "--remap-path-prefix=$raiz=lokes") -join [char]0x1f
    Write-Host '1/4 compilando o jogo (demora varios minutos)' -ForegroundColor Magenta
    Set-Location -LiteralPath $atalho
    cargo build --release -p larp
    if ($LASTEXITCODE -ne 0) { throw 'a compilacao do jogo falhou' }
    Write-Host '2/4 compilando o launcher' -ForegroundColor Magenta
    Set-Location -LiteralPath (Join-Path $atalho 'lokes-app')
    cargo build --release
    if ($LASTEXITCODE -ne 0) { throw 'a compilacao do launcher falhou' }
} finally {
    $env:CARGO_ENCODED_RUSTFLAGS = $antes
    Set-Location -LiteralPath $raiz
    # So o atalho: a pasta para onde ele aponta fica.
    [IO.Directory]::Delete($atalho)
}

Write-Host '3/4 montando e conferindo' -ForegroundColor Magenta
New-Item -ItemType Directory -Force $Saida | Out-Null
& (Join-Path $PSScriptRoot 'montar-pacote.ps1') -Base $Base -Saida $pasta
foreach ($f in 'Lokes.exe', 'bin\Lokes.exe', 'bin\launch.ps1', 'bin\fsr', 'bin\D3D12', 'bin\shader-replace', 'options.ini', 'LEIA-ME.txt', 'CREDITOS.txt') {
    if (-not (Test-Path -LiteralPath (Join-Path $pasta $f))) { throw "falta $f no pacote" }
}
foreach ($f in 'data', 'cache', 'logs', 'backups', 'game-dir.txt') {
    if (Test-Path -LiteralPath (Join-Path $pasta $f)) { throw "$f e do jogador e nao pode ir no pacote" }
}
$usuario = Split-Path -Leaf $HOME
$latin = [Text.Encoding]::GetEncoding(28591)
$achados = @(foreach ($f in Get-ChildItem -LiteralPath $pasta -Recurse -File) {
    # Sem os zeros, o texto em UTF-16 tambem aparece.
    $texto = $latin.GetString([IO.File]::ReadAllBytes($f.FullName)).Replace("`0", '')
    $i = $texto.IndexOf($usuario, [StringComparison]::OrdinalIgnoreCase)
    if ($i -ge 0) {
        $de = [Math]::Max(0, $i - 20)
        "$($f.FullName.Substring($pasta.Length + 1)): $($texto.Substring($de, [Math]::Min(120, $texto.Length - $de)) -replace '[^\x20-\x7e]', ' ')"
    }
})
if ($achados) { $achados | Write-Host; throw 'o nome do usuario do Windows ficou nos arquivos acima: o zip nao foi feito' }

Write-Host '4/4 compactando e testando o zip' -ForegroundColor Magenta
& (Join-Path $env:SystemRoot 'System32\tar.exe') -a -c -f $zip -C $Saida $nome
if ($LASTEXITCODE -ne 0) { throw 'nao deu para compactar' }
$teste = Join-Path $env:TEMP ('lokes-teste-' + [guid]::NewGuid().ToString('N'))
try {
    Expand-Archive -LiteralPath $zip -DestinationPath $teste
    foreach ($f in Get-ChildItem -LiteralPath $pasta -Recurse -File) {
        $copia = Join-Path $teste $f.FullName.Substring($Saida.TrimEnd('\').Length + 1)
        if (-not (Test-Path -LiteralPath $copia) -or (Get-FileHash -LiteralPath $copia).Hash -ne (Get-FileHash -LiteralPath $f.FullName).Hash) { throw "no zip, $($f.Name) saiu diferente" }
    }
} finally { Remove-Item -LiteralPath $teste -Recurse -Force -ErrorAction SilentlyContinue }

Write-Host ("ZIP PRONTO: {0} ({1:N0} MB)" -f $zip, ((Get-Item -LiteralPath $zip).Length / 1MB)) -ForegroundColor Green

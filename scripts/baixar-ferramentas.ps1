# Prepara em src-tauri/ferramentas/ o Pandoc e o Typst que vão no instalador (RF-14).
# Pode ser repetido: um pacote já baixado só é reaproveitado se o SHA-256 conferir.
#
# Para atualizar uma ferramenta, troque versão e hash aqui e a versão no LICENCAS.txt.
# Mantenha o arquivo em UTF-8 com BOM: sem ele, o PowerShell 5.1 estraga os acentos.

$ErrorActionPreference = 'Stop'
# No PowerShell 5.1, a barra de progresso deixa o download muitas vezes mais lento.
$ProgressPreference = 'SilentlyContinue'
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12

$raiz = Split-Path -Parent $PSScriptRoot
$cache = Join-Path $raiz 'target/ferramentas'
$destino = Join-Path $raiz 'src-tauri/ferramentas'
$licencas = Join-Path $raiz 'src-tauri/LICENCAS.txt'

$pacotes = @(
    @{
        Nome     = 'Pandoc'
        Versao   = '3.15'
        Url      = 'https://github.com/jgm/pandoc/releases/download/3.15/pandoc-3.15-windows-x86_64.zip'
        Sha256   = 'e2a4ef90759932b574f4e4afcf624b7f8b9b14cbba8744e86266a9096d351247'
        Arquivos = @{
            'pandoc-3.15/pandoc.exe'    = 'pandoc.exe'
            'pandoc-3.15/COPYING.rtf'   = 'licencas/pandoc/COPYING.rtf'
            'pandoc-3.15/COPYRIGHT.txt' = 'licencas/pandoc/COPYRIGHT.txt'
        }
    },
    @{
        Nome     = 'Typst'
        Versao   = '0.15.1'
        Url      = 'https://github.com/typst/typst/releases/download/v0.15.1/typst-x86_64-pc-windows-msvc.zip'
        Sha256   = '19ce3551153c2fe7ee9fa2f95208310c8f4d3209fedb699e0333faf8913f6736'
        Arquivos = @{
            'typst-x86_64-pc-windows-msvc/typst.exe' = 'typst.exe'
            'typst-x86_64-pc-windows-msvc/LICENSE'   = 'licencas/typst/LICENSE'
            'typst-x86_64-pc-windows-msvc/NOTICE'    = 'licencas/typst/NOTICE'
        }
    }
)

function Test-Pacote($Pacote, $Zip) {
    (Test-Path $Zip) -and ((Get-FileHash $Zip -Algorithm SHA256).Hash -eq $Pacote.Sha256)
}

# O LICENCAS.txt vai no instalador e precisa citar as versões incluídas (RF-15).
function Assert-VersaoDocumentada($Pacote) {
    $linha = "$($Pacote.Nome) $($Pacote.Versao)"
    if ((Get-Content $licencas -Encoding UTF8) -notcontains $linha) {
        throw "LICENCAS.txt não tem a linha '$linha'. Atualize o arquivo."
    }
}

function Get-Pacote($Pacote) {
    $zip = Join-Path $cache (Split-Path -Leaf $Pacote.Url)
    if (Test-Pacote $Pacote $zip) { return $zip }

    Write-Host "Baixando $($Pacote.Nome) $($Pacote.Versao)..."
    Invoke-WebRequest -Uri $Pacote.Url -OutFile $zip -UseBasicParsing
    if (Test-Pacote $Pacote $zip) { return $zip }

    $obtido = (Get-FileHash $zip -Algorithm SHA256).Hash.ToLower()
    Remove-Item $zip
    throw "SHA-256 inesperado em $($Pacote.Url): esperado $($Pacote.Sha256), obtido $obtido."
}

function Install-Pacote($Pacote, $Zip) {
    $extraido = Join-Path $cache $Pacote.Nome
    Expand-Archive -Path $Zip -DestinationPath $extraido -Force
    foreach ($arquivo in $Pacote.Arquivos.GetEnumerator()) {
        $alvo = Join-Path $destino $arquivo.Value
        New-Item -ItemType Directory -Force (Split-Path -Parent $alvo) | Out-Null
        Copy-Item (Join-Path $extraido $arquivo.Key) $alvo -Force
    }
    Remove-Item $extraido -Recurse
}

New-Item -ItemType Directory -Force $cache | Out-Null
$pacotes | ForEach-Object { Assert-VersaoDocumentada $_ }
# Confere todos os pacotes antes de instalar o primeiro.
$zips = $pacotes | ForEach-Object { Get-Pacote $_ }
for ($i = 0; $i -lt $pacotes.Count; $i++) { Install-Pacote $pacotes[$i] $zips[$i] }
Write-Host "Ferramentas prontas em $destino"

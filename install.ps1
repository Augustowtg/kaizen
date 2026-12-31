# Instala o Terra no Windows a partir de uma release do GitHub:
#   irm https://raw.githubusercontent.com/Augustowtg/terra-ide/main/install.ps1 | iex
# Sem mais nada vem a última versão. Para escolher uma, defina antes:
#   $env:TERRA_REF = 'v0.0.1'
# No Git Bash, use o install.sh, que roda este script.
# Baixa o instalador, confere se ele chegou inteiro e instala em modo silencioso,
# só para o usuário atual. Instalar por cima atualiza o Terra e não mexe nos
# dados em %APPDATA%.
#
# Tudo fica dentro de um bloco: com `irm | iex` o script roda na sessão de quem
# chamou, que não deve herdar variáveis nem ser fechada por um `exit`.
& {
    $ErrorActionPreference = 'Stop'
    # A barra de progresso deixa o download do Windows PowerShell muito lento.
    $ProgressPreference = 'SilentlyContinue'

    $repo = 'Augustowtg/terra-ide'
    $releases = "https://github.com/$repo/releases"

    if ($env:OS -ne 'Windows_NT') { throw 'O Terra por enquanto só tem instalador para Windows.' }
    if (-not [Environment]::Is64BitOperatingSystem) { throw 'O Terra precisa de um Windows de 64 bits.' }
    [Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12

    $ref = "$env:TERRA_REF".Trim()
    if ($ref -and $ref -cnotmatch '^v[0-9]+\.[0-9]+\.[0-9]+\z') {
        throw "TERRA_REF inválido: '$ref'. Use o formato vX.Y.Z (ex.: v0.0.1). Nada foi instalado."
    }
    $which = if ($ref) { "tags/$ref" } else { 'latest' }

    try {
        $release = Invoke-RestMethod "https://api.github.com/repos/$repo/releases/$which" -UseBasicParsing
    } catch {
        if ($_.Exception.Response.StatusCode.value__ -eq 404) {
            if ($ref) {
                throw "A versão $ref do Terra não foi encontrada ($releases). Nada foi instalado."
            }
            throw "Ainda não há release publicada do Terra ($releases). Nada foi instalado."
        }
        throw "Não foi possível consultar o GitHub: $($_.Exception.Message) Nada foi instalado."
    }

    # O nome é o que o release.yml publica: Terra_X.Y.Z_x64-setup.exe, da tag vX.Y.Z.
    $name = "Terra_$($release.tag_name -replace '^v')_x64-setup.exe"
    $asset = $release.assets | Where-Object { $_.name -eq $name } | Select-Object -First 1
    if (-not $asset) {
        throw "A release $($release.tag_name) não tem o instalador $name ($releases). Nada foi instalado."
    }

    # Pasta nova a cada vez, para não rodar um arquivo que já estava lá.
    $dir = Join-Path ([IO.Path]::GetTempPath()) "terra-install-$([Guid]::NewGuid())"
    New-Item -ItemType Directory -Path $dir | Out-Null
    try {
        $setup = Join-Path $dir $name
        Write-Host "Baixando o Terra $($release.tag_name)..."
        try {
            Invoke-WebRequest $asset.browser_download_url -OutFile $setup -UseBasicParsing
        } catch {
            throw "O download falhou: $($_.Exception.Message) Nada foi instalado."
        }

        $size = (Get-Item $setup).Length
        if ($size -ne $asset.size) {
            throw "O arquivo veio incompleto ($size de $($asset.size) bytes). Nada foi instalado; rode o comando de novo."
        }
        # O GitHub informa o SHA-256 de cada arquivo da release ("sha256:...").
        if ($asset.digest -like 'sha256:*' -and (Get-FileHash $setup -Algorithm SHA256).Hash -ne $asset.digest.Substring(7)) {
            throw 'O arquivo baixado não confere com o publicado na release. Nada foi instalado.'
        }

        # O instalador silencioso encerra, sem perguntar, todo processo terra.exe
        # do usuário: o app com agentes rodando, ou a CLI do terraforme.
        $running = @(Get-Process -Name terra -ErrorAction SilentlyContinue)
        if ($running) {
            $list = ($running | ForEach-Object { "  PID $($_.Id) $($_.Path)" }) -join "`n"
            throw "Há um terra.exe em execução, que o instalador encerraria:`n$list`nFeche e rode o comando de novo. Nada foi instalado."
        }

        Write-Host 'Instalando...'
        $process = Start-Process $setup -ArgumentList '/S' -Wait -PassThru
        if ($process.ExitCode -ne 0) {
            throw "O instalador terminou com o código $($process.ExitCode). Baixe e rode à mão: $releases"
        }
        Write-Host "Terra $($release.tag_name) instalado. Abra pelo menu Iniciar."
    } finally {
        Remove-Item $dir -Recurse -Force -ErrorAction SilentlyContinue
    }
}

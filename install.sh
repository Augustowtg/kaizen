#!/usr/bin/env bash
# Instala o Terra no Windows, a partir do Git Bash:
#   curl -fsSL https://raw.githubusercontent.com/Augustowtg/terra-ide/main/install.sh | bash
# Para instalar uma versão específica:
#   curl -fsSL https://raw.githubusercontent.com/Augustowtg/terra-ide/main/install.sh | TERRA_REF=v0.0.1 bash
# Quem faz a instalação é o install.ps1, rodado pelo powershell.exe: ele lê o
# TERRA_REF do ambiente, e o código de saída dele é o deste script.

# Tudo dentro de uma função: com `curl | bash`, um download cortado não roda pela metade.
main() {
    set -eu

    case "$(uname -s)" in
        MINGW* | MSYS* | CYGWIN*) ;;
        *)
            echo "O Terra por enquanto só tem instalador para Windows (rode no Git Bash ou no PowerShell). Nada foi instalado." >&2
            exit 1
            ;;
    esac
    if ! command -v powershell.exe >/dev/null 2>&1; then
        echo "Não encontrei o powershell.exe no PATH. Nada foi instalado." >&2
        exit 1
    fi

    export TERRA_REF="${TERRA_REF:-}"
    url='https://raw.githubusercontent.com/Augustowtg/terra-ide/main/install.ps1'

    # O script vem por `irm`, que o lê como UTF-8; salvo em arquivo e rodado com
    # -File, o Windows PowerShell 5.1 estragaria os acentos. A saída também vai em
    # UTF-8, e a página de código do console volta ao que era no fim.
    command="
        \$ProgressPreference = 'SilentlyContinue'
        \$encoding = [Console]::OutputEncoding
        \$code = 0
        try {
            [Console]::OutputEncoding = New-Object Text.UTF8Encoding \$false
            Invoke-RestMethod '$url' -UseBasicParsing | Invoke-Expression
        } catch {
            [Console]::Error.WriteLine(\$_.Exception.Message)
            \$code = 1
        } finally {
            [Console]::OutputEncoding = \$encoding
        }
        exit \$code
    "
    # </dev/null: o PowerShell não pode consumir o resto deste script, que vem pelo stdin.
    powershell.exe -NoProfile -ExecutionPolicy Bypass -Command "$command" </dev/null
}

main "$@"

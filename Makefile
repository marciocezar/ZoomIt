# RustZoom — automação de build, testes, pacotes e documentação.
#
# Funciona em dois hosts:
#   - Windows (GNU Make 4.x; as receitas rodam no PowerShell)
#   - macOS   (make do Xcode CLT ou GNU Make; as receitas rodam no /bin/sh)
# Sem GNU Make no Windows, use o wrapper equivalente:  .\make.ps1 <alvo>
#
# Alvos que exigem um host específico falham com mensagem clara em vez de
# fingir sucesso (ex.: `make package-macos` no Windows).

VERSION := 0.1.0
ZOOMIT  ?= ZoomIt64.exe   # na raiz do repositório

ifeq ($(OS),Windows_NT)
  HOST := windows
  # O GNU Make do Chocolatey é 32-bit: sem isto o PowerShell abriria em WOW64
  # (ProgramFiles apontaria para "Program Files (x86)").
  ifdef PROCESSOR_ARCHITEW6432
    PWSH := $(subst \,/,$(or $(SystemRoot),$(SYSTEMROOT),C:/Windows))/Sysnative/WindowsPowerShell/v1.0/powershell.exe
  else
    PWSH := powershell.exe
  endif
  SHELL := $(PWSH)
  .SHELLFLAGS := -NoProfile -ExecutionPolicy Bypass -Command
  # Dentro do shell (já 64-bit), "powershell.exe" resolve para o 64-bit.
  PSF := powershell.exe -NoProfile -ExecutionPolicy Bypass -File
  PYTHON ?= python
  NEED_MAC = $(error Este alvo exige um Mac (macOS). Host atual: Windows)
  NEED_WIN =
else
  UNAME_S := $(shell uname -s)
  ifeq ($(UNAME_S),Darwin)
    HOST := macos
  else
    HOST := other
  endif
  PYTHON ?= python3
  NEED_WIN = $(error Este alvo exige Windows. Host atual: $(UNAME_S))
  NEED_MAC = $(if $(filter macos,$(HOST)),,$(error Este alvo exige um Mac (macOS). Host atual: $(UNAME_S)))
endif

.PHONY: help doctor doctor-windows doctor-macos setup-windows setup-macos \
        reference-info rea-check ghidra-check \
        build build-windows build-macos check-macos run test smoke-windows lint fmt fmt-check \
        package-windows package-macos install-macos uninstall-macos release checksums docs diagrams icons clean

help:
	@echo 'RustZoom $(VERSION) - host detectado: $(HOST)'
	@echo ''
	@echo 'Diagnostico:  doctor | doctor-windows | doctor-macos'
	@echo 'Setup:        setup-windows | setup-macos'
	@echo 'Analise:      reference-info [ZOOMIT=caminho] | rea-check | ghidra-check'
	@echo 'Build:        build | build-windows | build-macos | check-macos (type-check cruzado)'
	@echo 'Execucao:     run'
	@echo 'Qualidade:    test | smoke-windows (E2E, usa mouse/teclado) | lint | fmt | fmt-check'
	@echo 'Pacotes:      package-windows | package-macos'
	@echo 'Mac local:    install-macos [RESET=1] | uninstall-macos [PURGE=1]'
	@echo 'Release:      release | checksums'
	@echo 'Docs:         docs | diagrams | icons'
	@echo 'Limpeza:      clean'

# ---------------------------------------------------------------- diagnóstico
ifeq ($(HOST),windows)
doctor: doctor-windows
else
doctor: doctor-macos
endif

doctor-windows:
	$(NEED_WIN)$(PSF) scripts/setup/doctor-windows.ps1

doctor-macos:
	$(NEED_MAC)sh scripts/setup/doctor-macos.sh

# ---------------------------------------------------------------------- setup
setup-windows:
	$(NEED_WIN)$(PSF) scripts/setup/setup-windows.ps1

setup-macos:
	$(NEED_MAC)sh scripts/setup/setup-macos.sh

# -------------------------------------------------------------------- análise
reference-info:
	$(NEED_WIN)$(PSF) scripts/analysis/reference-info.ps1 -Path "$(ZOOMIT)"

rea-check:
	$(NEED_WIN)$(PSF) scripts/analysis/tools-check.ps1 -Tool rea

ghidra-check:
	$(NEED_WIN)$(PSF) scripts/analysis/tools-check.ps1 -Tool ghidra

# ---------------------------------------------------------------------- build
build:
	cargo build --release --workspace

build-windows:
	$(NEED_WIN)cargo build --release --workspace --target x86_64-pc-windows-msvc

build-macos:
	$(NEED_MAC)cargo build --release --workspace --target aarch64-apple-darwin

# Verificação de tipos do backend macOS a partir de qualquer host (não linka,
# não executa; NÃO substitui o teste em um Mac real).
check-macos:
	cargo check -p rustzoom --target aarch64-apple-darwin
	cargo clippy -p rustzoom --target aarch64-apple-darwin -- -D warnings

run:
	cargo run --release -p rustzoom

# ------------------------------------------------------------------ qualidade
test:
	cargo test --workspace

smoke-windows:
	$(NEED_WIN)$(PSF) scripts/test/windows-smoke.ps1

lint:
	cargo clippy --workspace --all-targets -- -D warnings

fmt:
	cargo fmt --all

fmt-check:
	cargo fmt --all -- --check

# -------------------------------------------------------------------- pacotes
package-windows:
	$(NEED_WIN)$(PSF) scripts/release/package-windows.ps1 -Version $(VERSION)

package-macos:
	$(NEED_MAC)sh scripts/release/package-macos.sh $(VERSION)

# Remove a versão anterior, assina com o certificado de desenvolvimento (se
# houver) e instala em /Applications. RESET=1 zera a permissão de Gravação de Tela.
install-macos:
	$(NEED_MAC)sh scripts/release/install-macos.sh $(VERSION) $(if $(RESET),--reset,)

# Remove o app e zera as permissões (TCC). PURGE=1 apaga também settings/log.
uninstall-macos:
	$(NEED_MAC)sh scripts/release/uninstall-macos.sh $(if $(PURGE),--purge,)

ifeq ($(HOST),windows)
release: fmt-check lint test package-windows checksums
else
release: fmt-check lint test package-macos checksums
endif

checksums:
ifeq ($(HOST),windows)
	$(PSF) scripts/release/checksums.ps1
else
	sh scripts/release/checksums.sh
endif

# --------------------------------------------------------------- documentação
docs:
	cargo doc --workspace --no-deps
	$(PYTHON) scripts/build/check_docs.py

diagrams:
ifeq ($(HOST),windows)
	$(PSF) scripts/build/export-diagrams.ps1
else
	sh scripts/build/export-diagrams.sh
endif

icons:
	cargo run --release -p rustzoom-render --example make_icons

# -------------------------------------------------------------------- limpeza
clean:
	cargo clean
ifeq ($(HOST),windows)
	if (Test-Path dist) { Remove-Item -Recurse -Force dist }
else
	rm -rf dist
endif

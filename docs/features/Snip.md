# Recorte de região (Snip)

**Atalhos:** Ctrl+6 (copiar) · Ctrl+Shift+6 (salvar PNG) · **Estado:** Windows ✅ · macOS 🟡

1. A tela do monitor sob o cursor é congelada e escurecida.
2. Arraste para selecionar. A região selecionada fica clara e um rótulo mostra o tamanho em pixels.
3. Ao soltar, a região é recortada da imagem **original** (sem o escurecimento) e:
   - Ctrl+6 → copiada para a área de transferência;
   - Ctrl+Shift+6 → salva em PNG na pasta de capturas.
4. Esc ou clique direito cancela.

Seleções com menos de 2 px de largura ou altura são ignoradas (clique acidental).

A mesma tela de seleção é usada por **Gravar região** (Ctrl+Shift+5, Windows), com `SnipPurpose::Record`.

Testes: unitário `render::snip_overlay_dims_outside_selection`; E2E: recorte de exatamente 400×200 verificado no clipboard.

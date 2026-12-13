// Regressão (01/12/2026): digitar num campo dentro do popup não pode tirar o foco do campo.
import { describe, expect, it } from "vitest";
import { fireEvent, render, screen } from "@testing-library/react";
import { useState } from "react";
import { Modal } from "./Modal";

function ComCampo() {
  const [nome, setNome] = useState("");
  return (
    // aoFechar novo a cada render, como nas telas
    <Modal titulo="Perfil" aberto aoFechar={() => setNome("")}>
      <button type="button">Escolher foto</button>
      <input aria-label="Nome" value={nome} onChange={(e) => setNome(e.target.value)} />
    </Modal>
  );
}

describe("Modal", () => {
  it("digitar_no_campo_mantem_o_foco", () => {
    render(<ComCampo />);
    const campo = screen.getByLabelText("Nome");
    campo.focus();
    fireEvent.change(campo, { target: { value: "A" } });
    fireEvent.change(campo, { target: { value: "An" } });
    expect(document.activeElement).toBe(campo);
    expect(campo).toHaveValue("An");
  });
});

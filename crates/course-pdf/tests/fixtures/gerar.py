"""Gera as fixtures .docx versionadas. Requer python-docx e Pillow.

Uso: python3 gerar.py [nome ...]   (sem nomes, gera todas)
Não regenere fixtures existentes sem necessidade: adicione novas.
"""
import io
import sys
from pathlib import Path

from docx import Document
from docx.oxml import OxmlElement
from docx.oxml.ns import qn
from docx.shared import Cm
from PIL import Image, ImageDraw

HERE = Path(__file__).parent


def new_document():
    """Imita o Word em português: o id do estilo é `Ttulo1`, o nome é `heading 1`."""
    document = Document()
    for level in (1, 2):
        style = document.styles[f"Heading {level}"]
        style.element.set(qn("w:styleId"), f"Ttulo{level}")
    return document


def picture(color, size=(640, 360)):
    image = Image.new("RGB", size, color)
    ImageDraw.Draw(image).ellipse((40, 40, size[0] - 40, size[1] - 40), fill="white")
    buffer = io.BytesIO()
    image.save(buffer, "PNG")
    buffer.seek(0)
    return buffer


def add_table(document, rows):
    table = document.add_table(rows=0, cols=len(rows[0]))
    table.style = "Table Grid"
    for row in rows:
        for cell, text in zip(table.add_row().cells, row):
            cell.text = text


def add_internal_link(paragraph, anchor, text):
    link = OxmlElement("w:hyperlink")
    link.set(qn("w:anchor"), anchor)
    run = OxmlElement("w:r")
    content = OxmlElement("w:t")
    content.text = text
    run.append(content)
    link.append(run)
    paragraph._p.append(link)


def add_bookmark(paragraph, name):
    start = OxmlElement("w:bookmarkStart")
    start.set(qn("w:id"), "1")
    start.set(qn("w:name"), name)
    end = OxmlElement("w:bookmarkEnd")
    end.set(qn("w:id"), "1")
    paragraph._p.insert(0, start)
    paragraph._p.append(end)


def referencia():
    """CA-01: abertura, três lições, subtítulos, imagem e tabela simples."""
    d = new_document()
    d.add_paragraph("Apresentação do curso de Rust.")
    p = d.add_paragraph("Texto com ")
    p.add_run("negrito").bold = True
    p.add_run(" e ")
    p.add_run("itálico").italic = True
    p.add_run(".")
    d.add_heading("Lição 01 — Instalação", 1)
    d.add_heading("Requisitos", 2)
    d.add_paragraph("Um computador", style="List Bullet")
    d.add_paragraph("Acesso à internet", style="List Bullet")
    d.add_picture(picture("navy"), width=Cm(8))
    d.add_paragraph("# isto não é um título, é texto comum")
    d.add_heading("Uso", 1)
    d.add_paragraph("Comandos principais:")
    add_table(d, [("Comando", "Efeito"), ("cargo build", "Compila"), ("cargo test", "Testa")])
    d.add_heading("Exercícios", 1)
    d.add_paragraph("Primeiro passo", style="List Number")
    d.add_paragraph("Segundo passo", style="List Number")
    d.add_picture(picture("darkgreen"), width=Cm(8))
    return d


def sem_abertura():
    """CA-02: o primeiro conteúdo já é `Título 1`, depois de um parágrafo vazio."""
    d = new_document()
    d.add_paragraph("")
    d.add_heading("Primeira", 1)
    d.add_paragraph("Conteúdo da primeira.")
    d.add_heading("Segunda", 1)
    d.add_paragraph("Conteúdo da segunda.")
    return d


def sem_titulo_1():
    """CA-03: só negrito e `Título 2`, que não iniciam lição."""
    d = new_document()
    d.add_paragraph().add_run("Lição falsa em negrito").bold = True
    d.add_heading("Subtítulo", 2)
    d.add_paragraph("Texto.")
    return d


def casos_reais():
    """Capa com estilo Título, links entre lições, `Título 1` vazio e imagem larga."""
    d = new_document()
    d.add_paragraph("Curso Completo", style="Title")
    d.add_paragraph("Material do aluno", style="Subtitle")
    add_internal_link(d.add_paragraph("Vá para "), "destino", "a segunda lição")
    d.add_heading("", 1)
    d.add_heading("Lição A", 1)
    local = d.add_paragraph("Parágrafo marcado na lição A.")
    add_bookmark(local, "local")
    add_internal_link(d.add_paragraph("Volte ao "), "local", "parágrafo marcado")
    d.add_picture(picture("maroon", (1600, 500)), width=Cm(30))
    second = d.add_heading('Lição B: "aspas", #cerquilha e C:\\pasta', 1)
    add_bookmark(second, "destino")
    d.add_paragraph("Fim $5 *literal* @usuario <rotulo>.")
    return d


FIXTURES = {
    "referencia": referencia,
    "sem-abertura": sem_abertura,
    "sem-titulo-1": sem_titulo_1,
    "casos-reais": casos_reais,
}

if __name__ == "__main__":
    for name in sys.argv[1:] or FIXTURES:
        FIXTURES[name]().save(HERE / f"{name}.docx")

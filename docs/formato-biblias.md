# Formato de biblias de Adora

Un archivo por versión, en UTF-8, de 64 MB como máximo. Adora no comprueba la licencia: quien importa responde de tener derecho a usar el texto.

## JSON (recomendado)

La plantilla está en [plantilla-biblia.json](../assets/plantilla-biblia.json) y se guarda también desde **Biblia › Biblias › Guardar plantilla**.

| Campo | Obligatorio | Qué es |
|---|---|---|
| `name` | No | Nombre completo. Si falta, se usa el del archivo |
| `abbreviation` | No | Sigla que sale en el selector y en la proyección, hasta 12 letras |
| `books[].name` | Sí | «Génesis», «Gn» o código «GEN». Con los 66 libros completos se usa su orden |
| `books[].chapters[].chapter` | Sí | Número de capítulo |
| `books[].chapters[].verses[].verse` | Sí | Número de versículo |
| `books[].chapters[].verses[].text` | Sí | Texto, sin notas ni títulos |

## Texto (.txt)

Un versículo por línea, con la referencia delante. El nombre del archivo es el nombre y la sigla.

    Génesis 1:1 EN el principio crió Dios los cielos y la tierra.
    Juan 3:16 Porque de tal manera amó Dios al mundo...

## Reglas para los dos

- Al menos 7000 versículos: la Biblia entera o el Nuevo Testamento.
- Solo los 66 libros. Los demás no se importan.
- Volver a importar con el mismo nombre reemplaza la versión anterior.

También se leen Zefania XML, OSIS, USFX, OpenSong, MyBible y MySword, y el JSON con 66 libros en orden y versículos en listas. No se leen archivos cifrados, ZIP, PDF ni Word.

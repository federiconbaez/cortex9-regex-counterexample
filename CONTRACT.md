# CONTRATO — cortex9-regex-counterexample (`rxeq`)

## Dolor
Refactorizar una regex (simplificarla, "optimizarla", portarla) sin saber si sigue aceptando exactamente lo mismo.
Los tests de ejemplo no alcanzan: la diferencia suele estar en un caso que nadie escribió.

## Dominio (puro)
- **Sintaxis** → AST: literales, escapes (`\d \w \s \D \W \S \n \t \xHH \u{H…}`), clases `[...]` y `[^...]`, `.`,
  alternativa, grupos (`(...)`, `(?:...)`, con nombre), cuantificadores `* + ? {m} {m,} {m,n}` y sus versiones lazy.
  Anclas `^ $ \A \z` solo en los extremos. Se rechaza con error claro lo que no es regular o no está soportado:
  backreferences, lookaround, flags en línea, cuantificadores posesivos.
- Semántica: coincidencia completa por defecto; `--search` equivale a buscar en cualquier parte (`Σ* R Σ*`, salvo anclas).
  `\d \w \s` son ASCII; `.` no incluye `\n`.
- **Términos** internados (hash-consing) con constructores inteligentes (asociatividad, conmutatividad e idempotencia de `|`,
  identidades de `ε` y `∅`, `(r*)* = r*`): así el conjunto de derivadas es finito.
- **Derivadas de Brzozowski** y **producto** de las dos expresiones: búsqueda en anchura sobre pares de derivadas.
  Si en un par una acepta y la otra no, el camino es un **testigo de longitud mínima**.
- El alfabeto se parte en **clases de caracteres** (mintérminos) según todas las clases que aparecen: una derivada por clase.
  El representante de cada clase prefiere letras, dígitos y ASCII imprimible para que el testigo sea legible.
- Modo `--subset`: verifica `L(A) ⊆ L(B)` y devuelve un string de A que B rechaza.

## Puertos
- `PairSource`: pares a comparar (argumentos o archivo de pares).
- `Reporter`: texto o JSON.

## CLI
```
rxeq [--search] [--subset] [--max-states N] [--json] A B
rxeq --pairs pares.tsv [--search] [--json]     # una línea por par: VIEJA<TAB>NUEVA; '# ' comenta
```
Códigos: 0 equivalentes (o inclusión válida); 2 hay testigo; 1 error de sintaxis o de lectura; 3 se superó `--max-states`.

## Aceptación
- 200 pares (aleatorios, mutaciones y reescrituras equivalentes) verificados contra un oráculo de fuerza bruta (crate `regex`):
  si `rxeq` dice equivalentes, ningún string corto los distingue; si da un testigo, el oráculo confirma que distingue
  y que ningún string más corto lo hace (testigo mínimo).
- Tests de dominio del parser, de los constructores inteligentes, de las clases y del modo inclusión.

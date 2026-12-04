# cortex9-regex-counterexample (`rxeq`)

Dice si dos regex aceptan **exactamente lo mismo**. Si no, devuelve **el string más corto** que las distingue y cuál de las dos lo acepta. Es una prueba sobre todos los strings posibles, no sobre una lista de ejemplos.

```bash
cargo install --git https://github.com/federiconbaez/cortex9-regex-counterexample
rxeq '\d{3}-\d{4}' '\d{3}-?\d{4}'
# distintas: "0000000" lo acepta B y no A (testigo más corto)
```

## El problema

Alguien "simplifica" `[0-9A-Za-z.-]` a `[\w.-]` en la regex de versiones, los tests pasan y en producción empieza a aceptar `1.0.0-_`. Los tests de ejemplo solo cubren los casos que alguien escribió, y la diferencia casi siempre está en otro.

## Como gate de CI

Guardá los refactors en un archivo `VIEJA<TAB>NUEVA`. `rxeq --pairs` sale con 2 si alguno cambió el lenguaje. Esta es la salida real de `make demo` sobre [`examples/refactors.tsv`](examples/refactors.tsv):

```
examples/refactors.tsv:3: equivalentes (1 par de estados explorado)          [0-9]+  →  \d+
examples/refactors.tsv:5: distintas: "0000000" lo acepta B y no A            guion opcional
examples/refactors.tsv:7: distintas: "0.0.0-_" lo acepta B y no A            semver con \w
examples/refactors.tsv:9: distintas: "00" lo acepta B y no A                 octeto IPv4 con ceros
examples/refactors.tsv:11: equivalentes                                      fecha ISO con {2}
examples/refactors.tsv:13: distintas: "WARNING" lo acepta B y no A           niveles de log
examples/refactors.tsv:15: equivalentes                                      UUID con (…){3}
examples/refactors.tsv:17: equivalentes                                      color hex
examples/refactors.tsv:19: distintas: "-" lo acepta B y no A                 slug
examples/refactors.tsv:21: distintas: "a@\t.aa" lo acepta B y no A          \s → espacio
examples/refactors.tsv:23: equivalentes                                      v[12] → v(1|2)
```

```yaml
- run: cargo install --git https://github.com/federiconbaez/cortex9-regex-counterexample
- run: rxeq --pairs regex-refactors.tsv
```

## Verificación

- **200 pares** (aleatorios, mutaciones y reescrituras que conservan el lenguaje) contra un oráculo de fuerza bruta, el crate `regex`, sobre todos los strings de hasta 6 caracteres. Cuando `rxeq` dice "equivalentes", ningún string los distingue. Cuando da un testigo, el oráculo confirma que distingue y que **no hay uno más corto**.
- La salida de `examples/refactors.tsv` se compara contra [`examples/refactors.out`](examples/refactors.out).

## Cómo funciona

1. **Parser propio** → AST. Lo que no es lenguaje regular (backreferences, lookaround) se rechaza con la posición del error, igual que lo que cambiaría el significado sin avisar (flags en línea, cuantificadores posesivos).
2. **Términos internados** con constructores inteligentes: `|` es asociativa, conmutativa e idempotente, `ε` y `∅` son identidades y `(r*)* = r*`. Con eso, el conjunto de derivadas de una regex es finito.
3. **Derivadas de Brzozowski**: la derivada de `r` respecto de `c` acepta lo que `r` acepta después de leer `c`.
4. **Producto**: búsqueda en anchura sobre pares (derivada de A, derivada de B). Si en un par una acepta el string vacío y la otra no, el camino recorrido es el testigo. Por ser en anchura, es **de longitud mínima**.
5. **Alfabeto por clases**: los caracteres se agrupan según cómo los tratan todas las clases que aparecen (`\d`, `[a-f]`, `.`…). Así hay una derivada por clase, no una por carácter Unicode. El representante de cada clase prefiere letras, dígitos y ASCII imprimible para que el testigo se pueda leer.

## Uso

```bash
rxeq A B                         # coincidencia completa (como ^(?:A)$)
rxeq --search A B                # en cualquier parte del texto; respeta ^ y $
rxeq --subset A B                # ¿todo lo que acepta A lo acepta B?
rxeq --pairs pares.tsv           # una línea por par; '# ' comenta; "-" lee stdin
rxeq --json …                    # {"result": "differs", "witness": "...", "accepted_by": "b", ...}
rxeq --max-states 1000000 …      # límite de pares de estados
```

Códigos de salida: `0` equivalentes (o inclusión válida), `2` hay testigo, `1` error de sintaxis o de lectura, `3` se superó `--max-states`.

**Sintaxis soportada:** literales y escapes (`\d \w \s \D \W \S \n \t \r \xHH \x{…} \u{…}`), clases `[...]` y `[^...]` con rangos, `.` (todo menos `\n`), `|`, grupos `(...)`, `(?:...)` y con nombre, `* + ? {m} {m,} {m,n}` y sus versiones lazy, y anclas `^ $ \A \z` en los extremos. `\d \w \s` son **ASCII**.

## Arquitectura (hexagonal)

```
 main.rs ──► app::check ──► domain (puro): charset · syntax · term (derivadas) · equiv (producto)
                │
     puertos: PairSource                Reporter
                │                          │
 adaptadores: argumentos · archivo TSV     texto · JSON
```

`scripts/check-hexagonal.sh` falla si `src/domain` hace E/S.

## Desarrollo

```bash
make lint   # fmt + clippy -D warnings + chequeo hexagonal
make test   # dominio, oráculo de 200 pares y CLI de punta a punta
make demo   # refactors de ejemplo contra la salida esperada
```

## Límites

- Sin flags (`(?i)`, `(?s)`, `(?x)`), sin `\b` y sin clases Unicode `\p{…}`: se rechazan con error, no se ignoran.
- Las repeticiones `{m,n}` se expanden. Hay un tope de 1000 y algunas combinaciones, como `(a|b)*a(a|b){20}`, tienen un autómata exponencial: ahí `rxeq` sale con 3 en lugar de colgarse.
- Con `--search`, un ancla junto a una alternativa de primer nivel (`^a|b`) se rechaza por ambigua: agrupá con `(?:...)`.

# Kimün (km)

[![km score](.github/km-score.svg)](https://kimun.tools)

Una herramienta de línea de comandos rápida para analizar código, escrita en Rust. Ejecuta `km score` en cualquier proyecto para obtener una nota general de salud (de A++ a F--) en cinco dimensiones de calidad (complejidad cognitiva, duplicación, profundidad de indentación, esfuerzo de Halstead y tamaño de archivo), junto con la lista de los archivos que más atención necesitan.

```
$ km score
Code Health Score
──────────────────────────────────────────────────────────────────
 Project Score:  A (91.2)
 Files Analyzed: 142
 Total LOC:      19,084
──────────────────────────────────────────────────────────────────
 Dimension                 Weight   Score   Grade
──────────────────────────────────────────────────────────────────
 Cognitive Complexity         32%    84.1   B+
 Duplication                  21%   100.0   A++
 Indentation Complexity       16%    93.2   A+
 Halstead Effort              21%    87.5   A-
 File Size                    10%   100.0   A++
──────────────────────────────────────────────────────────────────

 Files Needing Attention (worst per-file scores, excl. duplication)
──────────────────────────────────────────────────────────────────
 Score  Grade  File                       Issues
──────────────────────────────────────────────────────────────────
  57.7  D-     ./src/deps/analyzer.rs     Cognitive: 36
  61.0  D      ./src/cogcom/analyzer.rs   Cognitive: 35
  70.3  C      ./src/smells/rules.rs      Cognitive: 20
  71.6  C      ./src/hal/tokenizer.rs     Cognitive: 22
  71.8  C      ./src/loc/mod.rs           Cognitive: 19
  72.8  C      ./src/knowledge/mod.rs     Cognitive: 21
  73.8  C+     ./src/dups/mod.rs          Cognitive: 19
  75.0  C+     ./src/cli_help.rs          Cognitive: 17
  75.6  C+     ./src/test_blocks.rs       Cognitive: 17
  77.3  B-     ./src/walk.rs              Cognitive: 16
──────────────────────────────────────────────────────────────────
```

Eso es Kimün midiendo su propio código: 140 archivos y 18.963 líneas de código, sin los tests, en 0,11 segundos en un Apple M3 Max. Contar los 235 archivos de `src/`, con los tests, le toma 0,04 segundos a `km loc` y 2,4 a `cloc`.

**Sitio web: [kimun.tools](https://kimun.tools/)** · [Un video de dos minutos](https://kimun.tools/#video) con la nota, las métricas, lo que git recuerda, el impacto de un cambio y la compuerta para CI · También [en inglés](README.md).

Además del puntaje agregado, Kimün ofrece 19 comandos especializados:

- **Métricas estáticas**: líneas de código por lenguaje (clasificadas como las clasifica [cloc](https://github.com/AlDanial/cloc)), detección de código duplicado (Regla de Tres), complejidad de Halstead, complejidad ciclomática, complejidad cognitiva (SonarSource), complejidad por indentación, dos variantes del índice de mantenibilidad (Visual Studio y verifysoft), detección de code smells, dependencias entre archivos y sus ciclos, un informe completo con todas las métricas, y un mapa del código como círculos anidados coloreados por cualquiera de ellas.
- **Análisis basado en git**: detección de hotspots (frecuencia de cambio × complejidad, método de Tornhill), churn (frecuencia de cambio pura), propiedad del código y mapas de conocimiento con `git blame`, acoplamiento temporal entre archivos que cambian juntos, impacto de un diff (difusión y cambios conjuntos que faltan), resumen de propiedad por autor y clasificación de archivos por antigüedad (Active / Stale / Frozen).
- **Para agentes de código**: todos los comandos que miden pueden responder en JSON, y `km ai` es una integración opcional con Claude que ejecuta las herramientas y escribe un informe narrativo. Ningún otro comando llama a un modelo.

> Aviso: este repositorio no es la aplicación de notas para la consola `kimun`, escrita en Rust por nico2sh. Ese proyecto está en https://github.com/nico2sh/kimun.

## Instalación

```bash
cargo install kimun              # desde crates.io
brew install lnds/kimun/kimun    # con Homebrew, en macOS y Linux
```

Cualquiera de los dos instala el binario `km`. También hay binarios listos para macOS (Apple Silicon), Linux (x86_64 y arm64) y Windows (x86_64) en la [página de releases](https://github.com/lnds/kimun/releases). Desde una copia de este repositorio, `cargo install --path .` lo compila desde el código fuente.

### Autocompletado para el shell

Genera e instala un script de autocompletado para tu shell:

```bash
# zsh
km completions zsh > ~/.zfunc/_km
# add to ~/.zshrc if not already present:
#   fpath=(~/.zfunc $fpath)
#   autoload -Uz compinit && compinit

# bash
km completions bash > /etc/bash_completion.d/km

# fish
km completions fish > ~/.config/fish/completions/km.fish
```

## Comandos

Dos convenciones valen para todos los comandos:

- **`--top N`** limita las filas de una tabla (20 por defecto), y el JSON solo cuando se indica; los totales de una tabla, los resúmenes `short` y `terse` y las anotaciones de CI (`github`, `codeclimate`) cubren siempre todos los archivos. Una fila de totales sobre más archivos de los que muestra lo dice: `Total (30 files, 20 shown)`.
- **Las rutas** se muestran relativas a la raíz del repositorio git, o al directorio analizado fuera de uno, sin `./` al inicio, desde cualquier directorio en que se ejecute km y como sea que se escriba la ruta, así que la salida de dos comandos se puede cruzar.

### `km loc` -- Contar líneas de código

```bash
km loc [path]
```

Ejecútalo en el directorio actual:

```bash
km loc
```

Ejecútalo en una ruta específica:

```bash
km loc src/
```

Los archivos de tests quedan fuera por defecto, así que los totales son menores que los de `cloc` sobre el mismo directorio. Con `--include-tests` ambos cuentan los mismos archivos, salvo el código de los [submódulos](#submódulos) y de otros repositorios anidados en el árbol: km lo deja fuera si no se da `--submodules`, como `cloc --vcs=git`. Bajo la tabla, cuando hay más de uno, van las líneas de cada [tipo de archivo](#tipos-de-archivo): code, docs, infra y data (`kinds` en el JSON).

Opciones:

| Flag | Descripción |
|------|-------------|
| `-v`, `--verbose` | Muestra estadísticas de resumen (archivos leídos, únicos, ignorados, tiempo transcurrido) |
| `--by-author` | Desglosa las líneas de código por autor de git (requiere un repositorio git) |
| `--no-copies` | Con `--by-author`, no sigue las líneas copiadas entre archivos (ver [Quién escribió cada línea](#quién-escribió-cada-línea)) |
| `--include-tests` | Cuenta también los archivos y directorios de tests (por defecto quedan fuera) |
| `--format {table,json,short,terse}` | Formato de salida (por defecto: table) |

Ejemplo de salida:

```
────────────────────────────────────────────────────────────────────
 Language                Files        Blank      Comment         Code
────────────────────────────────────────────────────────────────────
 Rust                        5          120           45          850
 TOML                        1            2            0           15
────────────────────────────────────────────────────────────────────
 SUM:                        6          122           45          865
────────────────────────────────────────────────────────────────────
```

### `km dups` -- Detectar código duplicado

Encuentra bloques de código duplicado entre archivos con una ventana deslizante. Aplica la **Regla de Tres**: los duplicados que aparecen 3 veces o más se marcan como **CRITICAL** (se recomienda refactorizar), y los que aparecen dos veces como **TOLERABLE**.

Los archivos y directorios de tests se excluyen por defecto, porque los tests suelen contener repetición intencional.

Las ocurrencias de un grupo nunca se solapan dentro de un archivo, así que una racha de líneas repetidas (una tabla de `0xFF`) no es una copia de sí misma. Un bloque crece mientras todas sus ocurrencias sigan coincidiendo, aunque las líneas que siguen aparezcan también en otro lugar. Las líneas duplicadas de un proyecto se cuentan una vez cada una, en cuantos grupos estén, así que nunca superan las líneas de código.

```bash
km dups [path]
```

Opciones:

| Flag | Descripción |
|------|-------------|
| `-r`, `--report` | Muestra un informe detallado con la ubicación de los duplicados y muestras de código |
| `--show-all` | Muestra todos los grupos de duplicados (por defecto: los 20 primeros) |
| `--min-lines N` | Mínimo de líneas para un bloque duplicado (por defecto: 6). Con cero se desactiva la detección de duplicados. |
| `--include-tests` | Incluye los tests, ejemplos y benchmarks en el análisis (excluidos por defecto) |
| `--include-imports` | Cuenta las [declaraciones de import](#declaraciones-de-import) como código duplicado (se omiten por defecto) |
| `--max-duplicates N` | Termina con código 1 si los grupos de duplicados superan este límite (`--max-duplicates 0` falla con cualquier duplicado) |
| `--max-dup-ratio PERCENT` | Termina con código 1 si la proporción de líneas duplicadas supera este porcentaje (p. ej. `--max-dup-ratio 5.0`) |
| `--fail-on-increase REF` | Termina con código 1 si la proporción de duplicación actual es mayor que en la ref de git indicada (p. ej. `origin/main`). Evita que la deuda crezca en silencio en CI. La ref se lee con las mismas reglas que el árbol de trabajo: [submódulos](#submódulos) y [`.gitignore`](#gitignore) |
| `--fail-on-more-duplicated-lines REF` | Termina con código 1 si hay más líneas duplicadas que en la ref de git indicada. Compara una cantidad, no una proporción: quitar código que no tiene copias no lo hace fallar, y el código nuevo no puede ocultar una copia nueva. La ref se lee igual que con `--fail-on-increase` |
| `--format {table,json,short,terse}` | Formato de salida (por defecto: table) |

Ejemplo de salida resumida:

```
────────────────────────────────────────────────────────────────────
 Duplication Analysis

 Total code lines:                                             3247
 Duplicated lines:                                              156
 Duplication:                                                  4.8%

 Duplicate groups:                                               12
 Files with duplicates:                                           8
 Largest duplicate:                                        18 lines

 Rule of Three Analysis:
   Critical duplicates (3+):     7 groups,    96 lines
   Tolerable duplicates (2x):    5 groups,    60 lines

 Assessment:                                                    Good
────────────────────────────────────────────────────────────────────
```

Ejemplo de salida detallada (`--report`):

```
────────────────────────────────────────────────────────────────────
 [1] CRITICAL: 18 lines, 3 occurrences (36 duplicated lines)

   src/parser.rs:45-62
   src/formatter.rs:120-137
   src/validator.rs:89-106

 Sample:
   fn process_tokens(input: &str) -> Vec<Token> {
       let mut tokens = Vec::new();
       for line in input.lines() {
       ...

────────────────────────────────────────────────────────────────────
 [2] TOLERABLE: 12 lines, 2 occurrences (12 duplicated lines)

   src/main.rs:100-111
   src/cli.rs:200-211

 Sample:
   match result {
       Ok(value) => {
       ...
────────────────────────────────────────────────────────────────────
```

#### Declaraciones de import

Los archivos que necesitan los mismos módulos escriben las mismas líneas sin repetir lógica alguna, así que la detección de duplicados deja fuera las declaraciones de import, en todas las líneas que ocupen:

| Lenguaje | Se omite |
|----------|----------|
| Go | líneas `import` y bloques `import (…)` |
| Rust | `use` y `extern crate`, incluido `pub use` |
| Java, Kotlin | `import` |
| Python | `import` y `from … import` |
| JavaScript, TypeScript | declaraciones `import`, no la expresión `import()` ni `export … from` |

Esas líneas no cuentan como duplicadas ni entran en el total de líneas de código de la proporción de duplicación. Los imports de otros lenguajes se siguen leyendo. Esto vale en todos los lugares donde se mide duplicación: `dups`, `score`, `report` e `init`. `--include-imports`, en `dups`, `score` y `score diff`, las lee como cualquier otra línea.

#### Patrones de test excluidos

Por defecto, `km dups` omite los archivos que siguen las convenciones habituales de test:

- **Directorios**: `tests/`, `test/`, `__tests__/`, `spec/`, y los proyectos de prueba de .NET, con el nombre de lo que prueban (`App.Tests/`, `Orders.UnitTests/`, `Api.IntegrationTest/`)
- **Ejemplos y benchmarks**: `examples/`, `example/`, `benches/`, `bench/`, `benchmarks/`, `benchsuite/`, código que se ejecuta para mostrar o medir el proyecto y no se distribuye con él
- **Por extensión**: `*_test.rs`, `*_test.go`, `test_*.py`, `*.test.js`, `*.spec.ts`, `*Test.java`, `*_test.cpp` y más
- **Módulos de test de Rust**: un archivo declarado bajo `#[cfg(test)]` sin cuerpo (`#[cfg(test)] mod testutil;`, con o sin `#[path]`), y los módulos que están debajo de él

Las mismas reglas valen para todos los comandos. Usa `--include-tests` para analizarlos también, y `--list-excluded` para ver qué archivos quedan fuera y por qué.

#### Tests en línea

Rust guarda los tests dentro del archivo fuente, bajo `#[cfg(test)]`. Todo comando que mide código deja esos ítems fuera junto con los archivos de test: `dups`, `indent`, `hal`, `cycom`, `cogcom`, `mi`, `miv`, `smells`, `hotspots`, `score` y las métricas de `report`. Solo se omite el ítem bajo el atributo, así que el código que sigue a un módulo de tests sí se mide. `--include-tests` los trae de vuelta.

`km loc` y los conteos de líneas de `km report` los siguen contando: son líneas del archivo, tal como las cuenta `cloc`.

#### Archivos generados, datos y prosa

Los comandos que miden código (`dups`, `indent`, `hal`, `cycom`, `cogcom`, `mi`, `miv`, `smells`, `score`, `report`, `init`, `hotspots`, `churn`, `tc`) dejan fuera:

- **Archivos generados**, por nombre (archivos lock, `*.min.js`, `*.bundle.js`, `*.pb.go`, `*_pb2.py`, `*.generated.*`) o por contenido:
  - un comentario en las primeras 20 líneas que dice que el archivo es generado y no se debe editar (el `// Code generated ... DO NOT EDIT.` de Go, protoc) o modificar (el `GENERATED CODE - DO NOT MODIFY BY HAND` de Dart);
  - `@generated`, o el `<auto-generated` de C#;
  - el encabezado de Bison o de Flex, o las funciones auxiliares que esbuild pone al inicio de un bundle;
  - la salida de un bundler: un comentario `sourceMappingURL` al final del archivo, o un `<nombre>.map` al lado.
- **Datos y prosa**: JSON, YAML, TOML, XML, Markdown, Text, Properties y archivos PO. Su indentación es estructura, no anidamiento, y cambian en cada versión sin ser código.

`km knowledge` y `km authors` dejan fuera los archivos generados. `km loc` y `km deps` leen todos los archivos: las líneas son líneas, y el código generado igual se importa.

#### Tipos de archivo

Cada archivo es de un tipo:

| Tipo | Archivos |
|------|----------|
| `code` | Código fuente |
| `docs` | Markdown, reStructuredText y texto plano |
| `infra` | Terraform, Dockerfiles, y el YAML que es infraestructura: workflows de GitHub, `.gitlab-ci.yml` y otros pipelines de CI, archivos de Compose, charts de Helm, Kustomize, Ansible (`playbooks/`, `roles/*/tasks/`, …), manifiestos de Kubernetes (`apiVersion` y `kind`), plantillas de CloudFormation |
| `data` | JSON, TOML, XML, el resto del YAML, Properties y archivos PO |

`--kind` elige los tipos que lee un comando, en todos los comandos que leen archivos: `--kind docs`, `--kind code,infra`, `--kind all`. Sin él nada cambia: cada comando lee lo que siempre ha leído, y la infraestructura escrita en un lenguaje de código (Terraform, Dockerfiles) se mide como código. Para medir solo código, usa `--kind code`, o pon `separate = true` bajo `[kinds]` en `.kimun.toml` para que sea lo habitual; `[kinds]` también puede declarar el tipo de archivos por glob. `--list-excluded` nombra los archivos que `--kind` deja fuera. Los comandos que leen el historial de git también lo aceptan: `km churn --kind docs` da los documentos que más se reescriben, `km age --kind docs` los que nadie toca hace un año, `km knowledge --kind infra` los módulos de Terraform que conoce una sola persona, y [`km tc --across`](#km-tc----análisis-de-acoplamiento-temporal) la documentación y la infraestructura que cambian con el código (Jiang & Adams, MSR 2015, sobre la infraestructura que coevoluciona con el código). Los comandos `km docs` leen los documentos y [`km infra smells`](#km-infra-smells----olores-de-seguridad-del-código-de-infraestructura) la infraestructura, diga lo que diga `--kind`.

#### Submódulos

El código de un submódulo no es del proyecto: el recorrido se detiene en un submódulo, y en cualquier otro repositorio anidado en el árbol (un clon, un worktree), en el árbol de trabajo y en una ref por igual. Así el puntaje de un repositorio no depende de si se corrió `git submodule update`, y un submódulo no mueve `--trend` en un árbol que no cambió. Un directorio que no es un repositorio ni está dentro de uno, como `~/src`, lee cada repositorio que contiene; bajo un directorio guardado en git, como un directorio personal, están anidados y quedan fuera. `--submodules`, o `submodules = true` bajo `[walk]` en `.kimun.toml`, los lee en ambos lados: en una ref, cada submódulo en el commit que la ref registra; un clon o un worktree guardado en el árbol no tiene con qué compararse en una ref, y se lee como un directorio sin seguimiento. Un submódulo que no se puede leer en la ref (sin checkout, o con su commit sin traer en un clon superficial) queda fuera en ambos lados, con un aviso que dice qué ejecutar; con `--gate-scope changed`, lo que cambió un submódulo cuenta como archivos modificados. `--list-excluded` nombra cada repositorio que el recorrido deja fuera. `km impact`, que lee el árbol por su cuenta, entra en los submódulos como antes; `km docs refs` revisa los documentos de un submódulo solo con `--submodules`, aunque un enlace a uno sigue encontrando su archivo.

#### .gitignore

El recorrido deja fuera lo que coincide con `.gitignore`, `.git/info/exclude` y el archivo global de exclusiones (`core.excludesFile` de la configuración global de git), en el árbol de trabajo y en una ref por igual: un archivo con seguimiento bajo una ruta ignorada no lo lee ningún lado, así que no mueve `--trend` en un árbol que no cambió. En una ref se aplican los `.gitignore` de la ref, así que un cambio en ellos cambia lo que se lee, como el cambio de cualquier archivo; un submódulo leído con `--submodules` sigue los suyos, como en el árbol de trabajo. `--no-gitignore`, o `gitignore = false` bajo `[walk]` en `.kimun.toml`, lee lo que coincide con ellos, en ambos lados: para proyectos donde `.gitignore` oculta código que debería contar. Los archivos sin seguimiento que coinciden, como la salida de una compilación (`target/`) o las dependencias (`node_modules/`), existen solo en el árbol de trabajo, así que con él `--trend` y los gates los cuentan como parte del cambio: déjalos fuera con `--exclude-dir` o `[exclude]`, o ejecútalo en un checkout limpio.

### `km indent` -- Complejidad por indentación

Mide la complejidad de cada archivo a partir de su indentación: la desviación estándar de las profundidades de indentación y la profundidad máxima. Una desviación estándar más alta sugiere un flujo de control más complejo.

```bash
km indent [path]
```

La profundidad se lee como estructura, no como diagramación. Una línea que continúa una instrucción queda a lo más un nivel más adentro que la línea que continúa: los argumentos alineados bajo un paréntesis de apertura, una línea que sigue a otra terminada en `::`, `&&`, `||`, `|>`, `|` o `\`, y una línea que empieza con `.`, `|`, `&&` o `||`. Dentro de un bloque abierto entre paréntesis (el cuerpo de una closure o de un `fn` de Elixir), las profundidades vuelven a contar desde ese bloque. Un archivo con menos de 10 líneas de código no se clasifica (`-`): la dispersión de unas pocas líneas no dice nada. Los archivos de datos y prosa quedan fuera.

Opciones:

| Flag | Descripción |
|------|-------------|
| `--format {table,json,short,terse}` | Formato de salida (por defecto: table) |
| `--include-tests` | Incluye los tests, ejemplos y benchmarks en el análisis (excluidos por defecto) |

### `km hal` -- Métricas de complejidad de Halstead

Calcula las [métricas de complejidad de Halstead](https://en.wikipedia.org/wiki/Halstead_complexity_measures) por archivo, extrayendo operadores y operandos del código fuente.

```bash
km hal [path]
```

#### Métricas

| Símbolo | Métrica | Fórmula | Descripción |
|--------|--------|---------|-------------|
| n1 | Operadores distintos | -- | Operadores únicos en el código |
| n2 | Operandos distintos | -- | Operandos únicos en el código |
| N1 | Total de operadores | -- | Apariciones totales de operadores |
| N2 | Total de operandos | -- | Apariciones totales de operandos |
| n | Vocabulario | n1 + n2 | Tamaño del "alfabeto" usado |
| N | Longitud | N1 + N2 | Número total de tokens |
| V | Volumen | N * log2(n) | Tamaño de la implementación |
| D | Dificultad | (n1/2) * (N2/n2) | Propensión a errores |
| E | Esfuerzo | D * V | Esfuerzo mental para desarrollarlo |
| B | Bugs | V / 3000 | Bugs entregados estimados |
| T | Tiempo | E / 18 segundos | Tiempo de desarrollo estimado |

Un esfuerzo, un volumen y una cantidad de bugs más altos indican código más complejo y más propenso a errores.

Lenguajes con reglas de Halstead: Rust, Python, JavaScript, JSX, TypeScript, Go, C, C++, C#, Java, Objective-C, PHP, Dart, Ruby, Kotlin, Swift, shell (sh, Bash, Zsh), Kaikai, Elixir, Fortran, Pascal, Lua, Perl, Scala, Zig, Clojure, Erlang, F#, Haskell, Julia, Nim, OCaml y R. Los archivos en otros lenguajes no tienen métricas de Halstead. Las firmas de tipo de Haskell no ejecutan nada y quedan fuera, como las declaraciones de tipos de TypeScript.

En TypeScript se dejan fuera las declaraciones que no ejecutan nada (`interface`, los alias `type`, `import type`, `export type { … }`, `declare`): un archivo que solo tiene tipos no tiene métricas de Halstead, así que no llega a `km miv` ni a la dimensión de Halstead de `km score`.

Opciones:

| Flag | Descripción |
|------|-------------|
| `--format {table,json,short,terse}` | Formato de salida (por defecto: table) |
| `--include-tests` | Incluye los tests, ejemplos y benchmarks en el análisis (excluidos por defecto) |
| `--top N` | Filas de la tabla (por defecto: 20); el JSON lista todos los archivos salvo que se indique `--top` |
| `--sort-by METRIC` | Ordena por `effort`, `volume` o `bugs` (por defecto: `effort`) |

Ejemplo de salida:

```
Halstead Complexity Metrics
──────────────────────────────────────────────────────────────────────────────
 File                      n1   n2    N1    N2    Volume     Effort   Bugs
──────────────────────────────────────────────────────────────────────────────
 src/loc/counter.rs       139  116  3130  1169   34367.7   24070888  11.46
 src/main.rs               37   43   520   185    4457.0     354743   1.49
──────────────────────────────────────────────────────────────────────────────
 Total (2 files)                     3650  1354   38824.7   24425631  12.95
```

#### Lenguajes soportados

Rust, Python, JavaScript, JSX, TypeScript, Go, C, C++, C#, Java, Objective-C, PHP, Dart, Ruby, Kotlin, Swift, Shell (Bash/Zsh), Elixir, Kaikai, Fortran, Pascal (Delphi).

### `km cycom` -- Complejidad ciclomática

Calcula la complejidad ciclomática por archivo y por función contando los puntos de decisión (`if`, `for`, `while`, `&&`, `||`, etc.).

Qué cuenta, igual en todo lenguaje que lo tenga:

- cada condición y cada bucle: `if`, `else if` (`elif`, `elsif`, `elseif`), `for`, `foreach`, `while`, `unless`, `until`, `guard`, y un `do … while` una vez, por su `while`;
- cada `case` de un `switch` o un `select`, y cada brazo de un `match` de Rust o cláusula de un `case`, `cond` o `receive` de Elixir; el `switch` mismo no, ni una cláusula que acepta todo (`default`, `_`);
- cada `catch`, `except` y `rescue`;
- cada `&&`, `||`, `and`, `or`, `??` y operador ternario (`a ? b : c`).

Una palabra clave que nombra algo no es una rama: un método (`p.catch(f)`) y, en Ruby, Elixir, JavaScript y Swift, un símbolo o una clave (`:if`, `if: true`). Tampoco lo es una clausura de Rust sin parámetros: un `||` donde empezaría un operando (`x.unwrap_or_else(|| 0)`, `move || f()`), que `km cogcom` tampoco cuenta. Un `when` de Kotlin y una expresión `switch` de C# cuentan una vez sean cuantos sean sus brazos, porque ahí `->` y `=>` también son lambdas.

```bash
km cycom [path]
```

Opciones:

| Flag | Descripción |
|------|-------------|
| `--format {table,json,short,terse,github,codeclimate}` | Formato de salida (por defecto: table). `github` emite anotaciones de GitHub Actions; `codeclimate` (alias: `gitlab`) emite JSON de CodeClimate para GitLab Code Quality |
| `--include-tests` | Incluye los tests, ejemplos y benchmarks en el análisis (excluidos por defecto) |
| `--top N` | Filas de la tabla (por defecto: 20); el JSON lista todos los archivos salvo que se indique `--top` |
| `--min-complexity N` | Omite los archivos cuya función más compleja está por debajo de N; con `--per-function`, oculta también las funciones por debajo de N (por defecto: 1) |
| `--per-function` | Muestra el desglose por función |

#### Cómo se encuentran las funciones

`cycom`, `cogcom` y `smells` comparten un mismo detector de funciones. Una declaración se reconoce por el marcador de su lenguaje (`fn`, `def`, `func`, `function`, `defmacro`) o, en la familia C, por su forma, sobre la firma completa aunque ocupe varias líneas:

- parámetros en varias líneas, el nombre solo en la línea de arriba (estilo GNU), la `{` en la línea siguiente;
- una línea que empieza dentro de paréntesis abiertos (la continuación de una condición, un parámetro con atributo) nunca es una declaración, ni tampoco una anotación (`@Override`, `[HttpGet]`) o una clase anónima (`new Adapter() {`);
- las directivas de preprocesador y las líneas que un `\` final les une no son código: no declaran funciones ni suman complejidad;
- un tipo nunca es una función, aunque lleve paréntesis: `class Repo(private val db: Db) {`, `data class`, `enum class Color(val rgb: Int)`, `object Cache : Base(16) {`, `fun interface`, un `record Point(int x, int y) {` de Java o C# y un constructor primario de C#. Sus métodos se encuentran por separado. Una función de C que devuelve un tipo (`struct node *make(int v) {`) sigue siendo una función;
- en Kotlin las funciones se declaran solo con `fun`: una llamada con una lambda al final (`check(ready) {`) tiene la forma de una función de C y no lo es. Una declaración de una línea sin nada después que abra un cuerpo, como un miembro abstracto de una interfaz de Kotlin (`fun get(id: Int): Row?`), no tiene cuerpo;
- los operadores de C++ y C# son funciones (`Box::operator==`, `operator=`, `operator()`, `operator ==`), y también un método de Java cuya cláusula `throws` está en la línea siguiente a sus parámetros;
- los métodos de Go se nombran sin su receptor, y las extensiones de Kotlin sin el tipo que extienden (`fun <T> List<T>.second()` es `second`);
- en JavaScript y TypeScript, las funciones asignadas a un nombre (`res.send = function`, `const f = (x) => {`, `name: Type = <T>(x) => {`) toman ese nombre, una función pasada como argumento es `<anonymous>`, un método privado (`#count(x) {`) es una función, y las llaves de una expresión regular literal no son bloques;
- en Elixir, el código dentro de un bloque `quote` no es parte de la función que lo contiene, y las funciones que declara se miden por separado.

El código que queda fuera de toda función (el nivel superior de un script, un campo de una clase inicializado con una condición, un bloque estático) se mide como una entrada más, `<file>`: siempre cuando el archivo no tiene funciones, y si las tiene, solo cuando ese código tiene un punto de decisión (`km cycom`) o suma complejidad (`km cogcom`). Cuenta en el total, el máximo y el promedio del archivo como cualquier función. En `km cogcom` no tiene declaración: su primer bloque puede ser el de un `if`, y una instrucción en el margen izquierdo no está anidada. El `for` de una implementación de un trait de Rust (`impl Display for Level`) no es un ciclo.

### `km cogcom` -- Complejidad cognitiva

Calcula la complejidad cognitiva por archivo y por función con el [método de SonarSource](https://www.sonarsource.com/docs/CognitiveComplexity.pdf) (2017). A diferencia de la complejidad ciclomática, la complejidad cognitiva mide qué tan difícil es *entender* el código: penaliza las estructuras muy anidadas y premia el flujo de control lineal.

```bash
km cogcom [path]
```

Opciones:

| Flag | Descripción |
|------|-------------|
| `--format {table,json,short,terse,github,codeclimate}` | Formato de salida (por defecto: table). `github` emite anotaciones de GitHub Actions; `codeclimate` (alias: `gitlab`) emite JSON de CodeClimate para GitLab Code Quality |
| `--include-tests` | Incluye los tests, ejemplos y benchmarks en el análisis (excluidos por defecto) |
| `--top N` | Filas de la tabla (por defecto: 20); el JSON lista todos los archivos salvo que se indique `--top` |
| `--min-complexity N` | Omite los archivos cuya función más compleja está por debajo de N; con `--per-function`, oculta también las funciones por debajo de N (por defecto: 1) |
| `--per-function` | Muestra el desglose por función |
| `--sort-by METRIC` | Ordena por `total`, `max` o `avg` (por defecto: `total`) |

En los lenguajes de llaves una función termina donde sus llaves se balancean. Un cuerpo introducido por `=` (`fn f(x) = expr`, como en Kaikai, Kotlin o Scala) no tiene una llave de cierre propia: sigue mientras sus llaves estén abiertas y las líneas siguientes tengan más indentación que la declaración. `km cycom` encuentra las funciones de la misma manera.

En Python, Ruby y Elixir una función abarca las líneas con más indentación que su declaración, contadas desde la línea donde se cierra su firma: una firma repartida en varias líneas puede cerrarse a la indentación del `def` (`) -> int:`, como la formatea black). Un `rescue`, `ensure`, `else`, `catch` o `after` escrito a la indentación del `def` pertenece a la función.

Las palabras clave y las llaves se leen en orden a lo largo de cada línea, así que el código escrito en una línea obtiene el mismo puntaje que en varias: `if (a) { return 1 } else { return 2 }` es 2, y `for (v of xs) { if (y) { return v } }` es 3. El bloque de una palabra clave de control se abre en la siguiente `{`, en su misma línea o, en estilo Allman, en la siguiente, salvo una llave dentro de paréntesis (`if let Some(Foo { a }) = x {`); `else if` anida su bloque igual que `if` y `else`.

Además, según el artículo:

- una secuencia de operadores booleanos iguales suma 1, y cada cambio de operador 1 más; la secuencia sigue a través de paréntesis y llamadas (`x != null && x.isValid() && y` es 1) y en la línea siguiente cuando una de las dos líneas tiene un operador en el borde que comparten; una coma, un `;` o una llave la terminan;
- un operador ternario (`a ? b : c`) suma 1 más su anidamiento, como `if`;
- un bucle `do … while` cuenta una vez, por su `do`; `foreach` (C#, PHP) es un bucle y `elseif` (PHP) un `else if`; el `case` de Ruby es estructural y `and`/`or` son operadores booleanos;
- el cuerpo de una lambda o un closure anida, sin incremento propio (`x => {`, `() -> {`, `|x| {`);
- un salto a una etiqueta suma 1: `goto`, y `break` o `continue` que nombran una (`continue OUT;`, `break@outer`), salvo en Rust, donde un `break` puede llevar un valor;
- una palabra clave que nombra algo no cuenta: un método (`p.catch(f)`) y, en Ruby, Elixir, JavaScript y Swift, un símbolo o una clave (`:if`, `if: :active`).

En Python, Ruby, Elixir y los demás lenguajes que delimitan por indentación, el anidamiento de una línea es la cantidad de bloques que la rodean y anidan, sea cual sea el ancho de la sangría: una estructura de control, un `else`, una función anidada y un bloque pasado a una llamada (`do |x|`, `fn x ->`) anidan, mientras que `try:`, `with` y `begin` no, y una línea que sigue dentro de paréntesis abiertos conserva el anidamiento de la línea que continúa.

Dos reglas del artículo no se aplican: la recursión no suma, y el cuerpo de una estructura de control escrito sin llaves (`if (x)` y la instrucción en la línea siguiente) no anida.

En Elixir, `with`, `unless` y `receive` son incrementos estructurales como `case`, y `and`, `or`, `&&` y `||` cuentan como secuencias booleanas. Para `km cycom`, cada cláusula (`->`) de un `case`, `cond`, `receive` o `fn` de varias cláusulas es una rama, igual que cada etiqueta `case` de C, y `with`, `unless`, `and`, `or`, `&&` y `||` suman uno cada uno.

### `km mi` -- Índice de mantenibilidad (variante de Visual Studio)

Calcula el [índice de mantenibilidad](https://learn.microsoft.com/en-us/visualstudio/code-quality/code-metrics-maintainability-index-range-and-meaning) por archivo con la fórmula de Visual Studio. El MI se normaliza a una escala de 0 a 100, sin el término de peso de los comentarios.

```bash
km mi [path]
```

#### Fórmula

```
MI = MAX(0, (171 - 5.2 * ln(V) - 0.23 * G - 16.2 * ln(LOC)) * 100 / 171)
```

Donde V = volumen de Halstead, G = complejidad ciclomática, LOC = líneas de código.

#### Umbrales

| Puntaje MI | Nivel | Significado |
|----------|-------|---------|
| 20–100 | green | Buena mantenibilidad |
| 10–19 | yellow | Mantenibilidad moderada |
| 0–9 | red | Baja mantenibilidad |

Opciones:

| Flag | Descripción |
|------|-------------|
| `--format {table,json,short,terse}` | Formato de salida (por defecto: table) |
| `--include-tests` | Incluye los tests, ejemplos y benchmarks en el análisis (excluidos por defecto) |
| `--top N` | Filas de la tabla (por defecto: 20); el JSON lista todos los archivos salvo que se indique `--top` |
| `--sort-by METRIC` | Ordena por `mi` (ascendente), `volume`, `complexity` o `loc` (por defecto: `mi`) |

Ejemplo de salida:

```
Maintainability Index (Visual Studio)
──────────────────────────────────────────────────────────────────────
 File                       Volume Cyclo   LOC     MI  Level
──────────────────────────────────────────────────────────────────────
 src/loc/counter.rs        32101.6   115   731    0.0  red
 src/main.rs               11189.6    16   241   17.5  yellow
 src/loc/report.rs          6257.0    13   185   22.2  green
──────────────────────────────────────────────────────────────────────
 Total (3 files)                         1157    7.2
```

La fila Total es el MI de los archivos ponderado por sus líneas de código, con todo valor bajo 0 tomado como 0, igual que lo toma el modelo legacy de `km score`: unos pocos archivos chicos no pesan más que el grueso del código.

### `km miv` -- Índice de mantenibilidad (variante de verifysoft)

Calcula el [índice de mantenibilidad](https://www.verifysoft.com/en_maintainability.html) por archivo. El MI combina el volumen de Halstead, la complejidad ciclomática, las líneas de código y la proporción de comentarios en un solo puntaje de mantenibilidad.

Esta es la variante de verifysoft.com, que incluye un término de peso de los comentarios (MIcw) que premia el código bien comentado.

```bash
km miv [path]
```

#### Fórmula

```
MIwoc = 171 - 5.2 * ln(V) - 0.23 * G - 16.2 * ln(LOC)
MIcw  = 50 * sin(sqrt(2.46 * radians(PerCM)))
MI    = MIwoc + MIcw
```

Donde V = volumen de Halstead, G = complejidad ciclomática, LOC = líneas de código, PerCM = porcentaje de comentarios (convertido a radianes).

La escala no tiene cota inferior, tal como la define verifysoft. El índice se calcula una vez por archivo, y los dos términos logarítmicos crecen con el tamaño del archivo, así que un archivo largo de funciones triviales puede quedar bajo cero mientras un archivo corto con una sola función enredada queda en moderate; la fila `Total` promedia los archivos. Para una escala acotada a 0–100 usa `km mi`; para encontrar funciones enredadas, `km cogcom`.

#### Umbrales

| Puntaje MI | Nivel | Significado |
|----------|-------|---------|
| 85+ | good | Fácil de mantener |
| 65–84 | moderate | Mantenibilidad razonable |
| <65 | difficult | Difícil de mantener |

Opciones:

| Flag | Descripción |
|------|-------------|
| `--format {table,json,short,terse}` | Formato de salida (por defecto: table) |
| `--include-tests` | Incluye los tests, ejemplos y benchmarks en el análisis (excluidos por defecto) |
| `--top N` | Filas de la tabla (por defecto: 20); el JSON lista todos los archivos salvo que se indique `--top` |
| `--sort-by METRIC` | Ordena por `mi` (ascendente), `volume`, `complexity` o `loc` (por defecto: `mi`) |

Ejemplo de salida:

```
Maintainability Index
────────────────────────────────────────────────────────────────────────────────
 File                       Volume Cyclo   LOC  Cmt%   MIwoc      MI  Level
────────────────────────────────────────────────────────────────────────────────
 src/loc/counter.rs        32101.6   115   731   3.6   -16.2     2.8  difficult
 src/main.rs                8686.7    14   204  14.6    34.5    68.2  moderate
 src/util.rs                2816.9    18    76   9.5    55.4    84.7  moderate
────────────────────────────────────────────────────────────────────────────────
 Total (3 files)                         1011                  22.2
```

El MI de verifysoft no tiene cota inferior: un archivo grande puede quedar muy por debajo de 0 (`defs.rs` de ripgrep da −206), y pesa más el tamaño que la complejidad. Así está definida la variante; `km mi` es la acotada a 0–100. La fila Total se pondera por líneas de código con los valores bajo 0 tomados como 0, igual que en `km mi`.

### `km hotspots` -- Análisis de hotspots

Encuentra hotspots: archivos que cambian con frecuencia Y además tienen alta complejidad. Se basa en el método de Adam Tornhill ("Your Code as a Crime Scene").

```bash
km hotspots [path]
```

#### Fórmula

```
Score = Commits × Complexity
```

Los archivos con puntaje alto concentran el riesgo: cambian mucho y son complejos, así que son los candidatos más valiosos para refactorizar.

Por defecto, la complejidad se mide con la **indentación total** (la suma de los niveles lógicos de indentación de todas las líneas de código), siguiendo el método original de Tornhill en "Your Code as a Crime Scene". Usa `--complexity cycom` para medirla con la complejidad ciclomática, o `--complexity cogcom` para la cognitiva. Los documentos (`--kind docs`) se miden por sus líneas de texto sea cual sea la métrica, porque la indentación y las ramas no dicen nada de la prosa: `km hotspots --kind docs` encuentra los documentos largos que más se reescriben, como un archivo de instrucciones para agentes que crece cada semana. La infraestructura conserva la métrica pedida, porque la indentación de YAML y HCL es su estructura.

Requiere un repositorio git. Los commits de merge se excluyen de la cuenta. Los renombres se siguen: los commits de un archivo antes de un `git mv` cuentan para él con el nombre que tiene hoy, y un movimiento que deja el contenido igual no es un cambio. `km churn` y `km age` cuentan de la misma forma.

Un clon superficial (`git clone --depth 1`, el checkout que hacen muchos sistemas de integración continua) tiene solo los commits descargados, así que las cuentas de commits, los dueños y las edades que se leen de él salen cortos: cada comando que lee el historial lo avisa por stderr. Descarga el historial completo antes (`git fetch --unshallow`, o `fetch-depth: 0` en GitHub Actions).

Opciones:

| Flag | Descripción |
|------|-------------|
| `--format {table,json,short,terse}` | Formato de salida (por defecto: table) |
| `--include-tests` | Incluye los tests, ejemplos y benchmarks en el análisis (excluidos por defecto) |
| `--top N` | Filas de la tabla (por defecto: 20); el JSON lista todos los archivos salvo que se indique `--top` |
| `--sort-by METRIC` | Ordena por `score`, `commits` o `complexity` (por defecto: `score`) |
| `--since DURATION` | Considera solo los commits desde este momento (p. ej. `30d`, `6m`, `1y`) |
| `--complexity METRIC` | `indent` (por defecto, Tornhill), `cycom` (ciclomática) o `cogcom` (cognitiva); los documentos se miden por líneas |

Unidades de duración: `d` (días), `m` (meses, aprox. 30 días), `y` (años, aprox. 365 días).

Ejemplo de salida (por defecto, complejidad por indentación):

```
Hotspots (Commits × Total Indent Complexity)
──────────────────────────────────────────────────────────────────────────────
 File                    Language Commits Total Indent      Score
──────────────────────────────────────────────────────────────────────────────
 src/main.rs                 Rust      18        613      11034
 src/loc/counter.rs          Rust       7       1490      10430
 src/dups/detector.rs        Rust       7       1288       9016
 src/dups/mod.rs             Rust       9        603       5427
 src/report/mod.rs           Rust       4        998       3992
──────────────────────────────────────────────────────────────────────────────

Score = Commits × Total Indentation (Tornhill method).
High-score files are change-prone and complex — prime refactoring targets.
```

Ejemplo de salida (`--complexity cycom`):

```
Hotspots (Commits × Cyclomatic Complexity)
──────────────────────────────────────────────────────────────────────────────
 File                     Language Commits Cyclomatic      Score
──────────────────────────────────────────────────────────────────────────────
 src/loc/counter.rs           Rust       7        115        805
 src/dups/mod.rs              Rust       9         44        396
 src/main.rs                  Rust      18         21        378
 src/cycom/analyzer.rs        Rust       4         92        368
 src/dups/detector.rs         Rust       7         46        322
──────────────────────────────────────────────────────────────────────────────

Score = Commits × Cyclomatic Complexity.
High-score files are change-prone and complex — prime refactoring targets.
```

### `km knowledge` -- Análisis de propiedad del código

Analiza los patrones de propiedad del código con git blame (mapas de conocimiento). Se basa en el método de Adam Tornhill ("Your Code as a Crime Scene", capítulos 8 y 9).

```bash
km knowledge [path]
```

Identifica el riesgo de bus factor y la concentración del conocimiento por archivo. Los archivos generados (archivos lock, JS minificado, archivos que dicen ser generados, ver [Archivos generados, datos y prosa](#archivos-generados-datos-y-prosa)) se excluyen automáticamente.

#### Niveles de riesgo

| Riesgo | Condición | Significado |
|------|-----------|---------|
| CRITICAL | 1 persona es dueña de más del 80% | Alto riesgo de bus factor |
| HIGH | 1 persona es dueña del 60-80% | Concentración significativa |
| MEDIUM | 2-3 personas son dueñas de más del 80% entre todas | Concentración moderada |
| LOW | Bien distribuido | Propiedad sana |

#### Detección de pérdida de conocimiento

Usa `--since` para definir qué es "actividad reciente". Si el dueño principal de un archivo no tiene commits en ese período, el archivo se marca con riesgo de **pérdida de conocimiento**; si nadie hizo commits en el período, se marcan todos. Usa `--risk-only` para mostrar solo esos archivos; requiere `--since`. El conteo final es de todos los archivos en riesgo, junto con cuántos muestra `--top`.

Las cuentas de bots (`dependabot[bot]`, `github-actions[bot]`) no tienen conocimiento: sus líneas quedan fuera, y un archivo que solo escribieron bots no se lista. También quedan fuera los archivos generados y los de datos o prosa (JSON, YAML, Markdown, texto).

#### Quién escribió cada línea

La propiedad sale del blame del archivo tal como está commiteado en `HEAD`. Cuando el programa `git` está instalado, kimun ejecuta `git blame -w -M -C`: un cambio de espacios conserva al autor de la línea, y también lo conserva el código movido dentro de un archivo o desde otro archivo que cambió el mismo commit. Las revisiones listadas en `.git-blame-ignore-revs` (o en el archivo que indica `blame.ignoreRevsFile`) se omiten, así que un reformateo masivo no se queda con las líneas. Sin `git`, el blame lo hace libgit2: omite los cambios de espacios, pero no sigue el código movido ni ignora revisiones. Cuando `git blame` rechaza `.git-blame-ignore-revs` (una línea que no nombra ninguna revisión), kimun lo avisa y hace el blame sin él, todavía con `-w -M -C`. `km authors` y `km loc --by-author` leen el blame de la misma forma.

Seguir el código de un archivo a otro (`-C`) es la mayor parte del tiempo de un blame: en un repositorio grande, varias veces el resto. `--no-copies`, o `copies = false` bajo `[blame]` en `.kimun.toml`, hace el blame solo con `-w -M`. Es más rápido, y responde otra pregunta: el código movido a otro archivo pasa a ser de quien lo movió, así que el dueño y el riesgo de los archivos que recibieron código pueden cambiar. `km map --color-by knowledge` lee la clave.

El dueño principal de un archivo es el autor de la mayoría de sus líneas. Un empate se lo lleva el autor cuya línea más nueva en el archivo es la más reciente, y después la identidad (el email) que va primero en orden alfabético, así que el mismo repositorio nombra al mismo dueño en cada ejecución.

Opciones:

| Flag | Descripción |
|------|-------------|
| `--format {table,json,short,terse}` | Formato de salida (por defecto: table) |
| `--include-tests` | Incluye los tests, ejemplos y benchmarks en el análisis (excluidos por defecto) |
| `--top N` | Filas de la tabla (por defecto: 20); el JSON lista todos los archivos salvo que se indique `--top` |
| `--sort-by METRIC` | Ordena por `concentration`, `diffusion` o `risk` (por defecto: `concentration`) |
| `--since DURATION` | Define la ventana de actividad reciente para la pérdida de conocimiento (p. ej. `6m`, `1y`, `30d`) |
| `--risk-only` | Muestra solo los archivos con riesgo de pérdida de conocimiento |
| `--summary` | Agrupa por autor: archivos de los que es dueño, líneas, lenguajes, peor riesgo |
| `--bus-factor` | Muestra el bus factor del proyecto: cuántos colaboradores tienen que irse para que la mayor parte del código quede sin autor. No se puede combinar con `--author`, `--risk-only` ni `--summary` |
| `--bus-factor-threshold PCT` | Porcentaje del código, en líneas, hasta el que cuenta el bus factor (por defecto: 50) |
| `--author NAME` | Muestra solo los archivos cuyo dueño es este autor (busca la subcadena sin distinguir mayúsculas) |
| `--no-copies` | No sigue las líneas copiadas entre archivos: más rápido, y quien movió las líneas cuenta como su autor |

Ejemplo de salida:

```
Knowledge Map — Code Ownership
──────────────────────────────────────────────────────────────────────────────
 File                       Language  Lines  Owner         Own%  Contrib  Risk
──────────────────────────────────────────────────────────────────────────────
 src/loc/counter.rs             Rust    731  E. Diaz        94%        2  CRITICAL
 src/main.rs                    Rust    241  E. Diaz        78%        3  HIGH
 src/walk.rs                    Rust    145  E. Diaz        55%        5  MEDIUM
──────────────────────────────────────────────────────────────────────────────

Files with knowledge loss risk (primary owner inactive): 1
  src/legacy.rs (Former Dev)
```

Usa `--bus-factor` para calcular cuántos colaboradores tienen que irse para que la mayor parte del código quede sin nadie que lo haya escrito (el *truck factor* de Avelino et al., "A novel approach for estimating truck factors", ICPC 2016):

- Los **autores de un archivo** son aquellos a quienes blame les da al menos el 75% de las líneas de su autor principal. Un colaborador con unas pocas líneas en un archivo no es uno de sus autores.
- Los colaboradores se van de a uno, primero el que es autor de más líneas, hasta que más del 50% del código queda en archivos sin autor. El bus factor es cuántos se fueron. Los archivos pesan según sus líneas, así que un archivo de una línea no cuenta tanto como el núcleo del proyecto, y una cola larga de colaboradores ocasionales no sube el número.
- Con `--since`, los autores sin commits en esa ventana ya se fueron: el código que solo ellos escribieron queda huérfano antes de contar a nadie. Si eso ya supera el umbral, el bus factor es 0.
- Las personas se distinguen por email, leído a través de `.mailmap`, así que una dirección con varios nombres, o varias direcciones que el mailmap junta, son una sola persona. Esto también vale para `--summary`, `km authors` y `km loc --by-author`.

```
$ km knowledge --bus-factor --since 1y
Project Bus Factor: 2

 12% of the code is already in files whose authors have not committed in 1y.
 If these 2 contributors leave, 71% of the code is in files with no author left.
 Risk: HIGH — two people hold critical knowledge
 Authors of a file hold at least 75% of the lines of its main author; files weigh by lines; threshold 50%.

──────────────────────────────────────────────────────────────────────
 Rank  Author                Files     Lines    Share  Orphaned
──────────────────────────────────────────────────────────────────────
    1  E. Diaz                  41      8420   68.12%     48.3%
    2  A. Torres                 9      1490   12.06%     71.0%
    3  R. Soto                   6       940    7.61%
    4  M. Rojas (inactive)       3       610    4.94%
──────────────────────────────────────────────────────────────────────
```

`Orphaned` es el porcentaje del código que queda sin autor cuando ese colaborador y los que están más arriba se han ido.

### `km tc` -- Análisis de acoplamiento temporal

Analiza el acoplamiento temporal entre archivos a partir del historial de git. Se basa en el método de Adam Tornhill ("Your Code as a Crime Scene", cap. 7): los archivos que cambian juntos a menudo en los mismos commits tienen un acoplamiento implícito, aunque no se importen directamente.

```bash
km tc [path]
```

#### Fórmula

```
Coupling strength = shared_commits / min(commits_a, commits_b)
```

#### Niveles de acoplamiento

| Fuerza | Nivel | Significado |
|----------|-------|---------|
| >= 0.5 | STRONG | Los archivos cambian juntos la mayor parte del tiempo |
| 0.3-0.5 | MODERATE | Patrón apreciable de cambios conjuntos |
| < 0.3 | WEAK | Cambios conjuntos ocasionales |

Un acoplamiento alto entre módulos sin relación sugiere dependencias ocultas o problemas de arquitectura: considera extraer abstracciones compartidas.

Opciones:

| Flag | Descripción |
|------|-------------|
| `--format {table,json,short,terse}` | Formato de salida (por defecto: table) |
| `--top N` | Filas de la tabla (por defecto: 20); el JSON lista todos los pares salvo que se indique `--top` |
| `--sort-by METRIC` | Ordena por `strength` o `shared` (por defecto: `strength`) |
| `--since DURATION` | Considera solo los commits desde este momento (p. ej. `6m`, `1y`, `30d`) |
| `--min-degree N` | Mínimo de commits por archivo para incluirlo (por defecto: 3) |
| `--min-shared N` | Mínimo de commits que dos archivos deben compartir para formar un par (por defecto: 3) |
| `--max-changeset N` | Ignora como evidencia de acoplamiento los commits que tocan más de N archivos (por defecto: 30) |
| `--min-strength F` | Fuerza mínima de acoplamiento que se muestra (p. ej. `0.5` para ver solo el fuerte) |
| `--across` | Solo pares de archivos de tipos distintos: código con documentación, código con infraestructura. Lee todos los tipos salvo datos, a menos que `--kind` diga cuáles |
| `--include-ext`, `--exclude-ext`, `--exclude-dir`, `--exclude` | Filtros de ruta, aplicados a las rutas del historial |

Solo se emparejan archivos que todavía existen en el árbol de trabajo, y solo código: los archivos lock, los manifiestos, el YAML de CI y la documentación quedan fuera. Con una ruta, solo se emparejan los archivos que están bajo ella. Un commit masivo (más de `--max-changeset` archivos) relaciona archivos por accidente y se omite, igual que un revert junto con el commit que revierte (un mensaje que empieza con `Revert "`, o `Reapply "` para el revert de un revert, y nombra el commit): juntos no cambiaron nada. Esos commits también quedan fuera de los commits de cada archivo, así que los dos lados de la fuerza cuentan los mismos commits. Los pares igual de fuertes van por commits compartidos y después por ruta (con `--sort-by shared`, al revés), así que `--top` muestra los mismos pares en cada ejecución. Los archivos se siguen a través de los renombres detectados en el historial: los commits de un archivo antes de ser movido cuentan para él con el nombre que tiene hoy, y un movimiento que deja el contenido como estaba no es evidencia. Los archivos de un commit se cuentan antes de detectar renombres en él, así que una barrida de movimientos sigue siendo la barrida que `--max-changeset` deja fuera.

Ejemplo de salida:

```
Temporal Coupling — Files That Change Together
──────────────────────────────────────────────────────────────────────────────────
 File A                     File B                     Shared  Strength  Level
──────────────────────────────────────────────────────────────────────────────────
 src/auth/jwt.rs            src/auth/middleware.rs          12      0.86  STRONG
 lib/parser.rs              lib/validator.rs                 8      0.53  STRONG
 config/db.yaml             config/cache.yaml                6      0.35  MODERATE
──────────────────────────────────────────────────────────────────────────────────

12 coupled pairs found (3 shown). Showing pairs with >= 3 shared commits.
Strong coupling (>= 0.5) suggests hidden dependencies — consider extracting shared abstractions.
```

**Aviso:** un renombre se detecta por cuán similar queda el archivo tras el movimiento. Las ediciones anteriores pueden perderse si un archivo se mueve y se reescribe sustancialmente en el mismo commit.

### `km impact` -- Impacto de un diff

Mide hasta dónde llega un cambio, sea un PR o trabajo sin commit, antes de hacer el merge.

#### Qué es el blast radius

El **blast radius** (radio de impacto) de un cambio es la parte del sistema que puede comportarse distinto por su causa, más allá de los archivos que edita. Un cambio en una función no es solo esa función: es todo el código que la llama, y lo que llama a ese código. Si los tests propios de la función pasan y algo que la usa falla en producción, la falla estaba dentro del radio y fuera de los tests.

`km impact` lo mide en dos niveles, e informa qué lo resguarda:

| Nivel | El radio es | Se lee de |
|-------|---------------|-----------|
| Proyectos | Los proyectos del repositorio que dependen de los que cambiaron, directamente o a través de otros | Los manifiestos |
| Archivos fuente | Los archivos que llaman a las funciones que cambiaron, y los archivos que usan a esos | El grafo de dependencias del código |

En cada nivel el radio es una cuenta sobre un total: `3 of 6 projects`, `2 of 618 source files`. Responde **de cuánto del sistema hay que preocuparse**. A su lado viene **lo que está desprotegido**: los archivos dentro del radio que ningún test ejercita. Un radio amplio cubierto por completo con tests es un cambio que hay que hacer con cuidado; un solo archivo del radio sin test es donde se va a romper sin aviso, y el informe lo nombra.

Otras dos medidas describen el cambio en sí y no su alcance: qué tan disperso es (**difusión**), y qué archivos suelen cambiar con él y quedaron fuera (**radio lógico**).


```bash
km impact --since-ref origin/main [path]         # la rama en la que estás
km impact --since-ref main --until-ref feature   # una rama, sin cambiarte a ella
git diff main... | km impact --diff -               # un parche
km impact --pr 123                               # un pull request de GitHub
```

#### Qué se mide

| Origen | El cambio | El historial termina en | Los manifiestos y archivos se leen de |
|--------|------------|-----------------|-------------------------------|
| `--since-ref REF` | Desde donde `REF` y `HEAD` divergieron hasta el árbol de trabajo: cambios con commit, sin commit y sin seguimiento, y eliminaciones | Ese merge base | El árbol de trabajo |
| `--since-ref A --until-ref B` | Lo que `B` trae desde que divergió de `A`, sin importar qué rama tengas activa | Ese merge base | El árbol de `B` |
| `--diff FILE` | Un parche en formato git, desde un archivo o desde stdin (`-`) | `HEAD`, o donde `--since-ref` y `HEAD` divergieron si se indica | El árbol de trabajo |
| `--pr NUMBER` | Un pull request de GitHub | Como en el modo en que se resuelve | Como en el modo en que se resuelve |

Siempre es el cambio sobre todo el repositorio: `path` solo ubica el repositorio y no acota el análisis. Los archivos generados (archivos lock, recursos minificados) quedan fuera de todas las medidas.

**`--pr` requiere la [GitHub CLI](https://cli.github.com) (`gh`) instalada y autenticada.** kimun la ejecuta como un programa: no enlaza ningún cliente de GitHub ni guarda ningún token.

- Cuando el repositorio tiene los commits del pull request, se mide a partir de ellos, como entre dos refs. Un pull request integrado con squash o rebase, cuyo head nunca se trajo con fetch, se mide a partir del parche que sirve GitHub, leído contra el árbol del commit que lo integró. Su base y ese commit no se comparan: la base puede estar muchos merges atrás, y se contaría todo lo que se integró entre medio.
- En otro caso (un pull request desde un fork, o uno que no se trajo con fetch) su parche se obtiene de `gh pr diff` y se mide como cualquier otro parche, con un aviso en stderr. `git fetch origin pull/NUMBER/head` deja disponibles sus commits.

Un parche (`--diff`, o un pull request sin commits locales) se mide contra el árbol de trabajo, donde no está aplicado:

- debe estar en formato git con los prefijos `a/` y `b/`, tal como lo imprimen `git diff`, `git format-patch` y `gh pr diff`, sin colores;
- para una rama usa `git diff main...` (tres puntos): `git diff main` compara contra la punta de `main`, y muestra lo que `main` ganó desde entonces como si la rama lo hubiera deshecho. Para incluir el trabajo sin commit, `--since-ref main` es el camino directo;
- un proyecto que el parche crea no se conoce, así que sus archivos tienen alcance desconocido, y `--affected` lista todos los proyectos;
- si el parche ya está aplicado en `HEAD`, pasa `--since-ref` para que sus propios commits no se cuenten como historial.

#### Blast radius: proyectos

Qué proyectos del repositorio alcanza el diff. Pensado para monorepos, donde un cambio en una biblioteca compartida alcanza aplicaciones que su autor quizás no conoce.

Un **proyecto** es un directorio con un manifiesto. Un proyecto **depende** de otro cuando su manifiesto lo nombra como dependencia local; las dependencias hacia registros u otros repositorios se ignoran. Un archivo modificado pertenece al proyecto más cercano por encima de él. El radio es todo proyecto que depende de uno que cambió, directamente o a través de otros.

| Ecosistema | Manifiesto | Dependencias locales que se leen |
|-----------|----------|-------------------------|
| Rust | `Cargo.toml` | dependencias con `path`, `workspace = true` resuelto a través de `[workspace.dependencies]`, en `[dependencies]`, `[dev-dependencies]`, `[build-dependencies]` y sus formas `[target.*]` |
| JavaScript / TypeScript | `package.json` | cualquier dependencia cuyo nombre sea otro paquete del repositorio (workspaces de npm, yarn y pnpm), además de `file:` y `link:` |
| Elixir | `mix.exs` | dependencias con `path:` e `in_umbrella: true` |
| Go | `go.mod`, `go.work` | módulos requeridos que son otro módulo del repositorio, y `replace` con un directorio |
| Python | `pyproject.toml` | cualquier requisito cuyo nombre sea otro proyecto del repositorio (sin distinguir mayúsculas ni `-`, `_`, `.`), y los que tienen un `path` en `[tool.uv.sources]` o en las tablas de Poetry; se leen `[project]` (`dependencies`, `optional-dependencies`), `[dependency-groups]`, `[build-system] requires`, `[tool.poetry]` y los grupos de desarrollo de uv y PDM |
| Dart | `pubspec.yaml` | dependencias con `path`, y cualquier dependencia cuyo nombre sea otro paquete del repositorio, en `dependencies` y `dev_dependencies`. `dependency_overrides` y `pubspec_overrides.yaml` no se leen |
| Terraform | cualquier archivo `.tf`: un módulo es un directorio de ellos, con el nombre del directorio | bloques `module` cuyo `source` es una ruta local (`./`, `../`); las fuentes del registro, de git y otras remotas son externas. Un cambio en un módulo compartido alcanza los módulos y los stacks o ambientes que lo llaman |

```
Blast radius — projects reached through their manifests
──────────────────────────────────────────────────────────────────────────────
 3 of 6 projects reached (50%), 2 direct
 Changed: libs/core

 Changed    Reaches         Distance  Scope  Via
 libs/core  apps/inventory         1
 libs/core  libs/locker            1
 libs/core  apps/parcels           2         libs/locker
──────────────────────────────────────────────────────────────────────────────
Changed files outside every project (reach unknown): Makefile
```

- **Scope**: una dependencia `dev` (solo de desarrollo o de test) alcanza al dependiente, cuyos tests usan el proyecto que cambió, y se detiene ahí: el proyecto que cambió no es parte de lo que el dependiente entrega, así que no se alcanza a los dependientes del dependiente. Las dependencias `build` y `optional` siguen adelante igual que las de ejecución.
- **Raíces de workspace**: un `Cargo.toml` con `[workspace]`, un `package.json` con `workspaces` (o junto a un `pnpm-workspace.yaml`), un `mix.exs` umbrella con `apps_path`, un `go.work`, un `pyproject.toml` con `[tool.uv.workspace]`, un `pubspec.yaml` con `workspace`. Un cambio en el manifiesto o en el archivo lock de una de esas raíces (`Cargo.lock`, `package-lock.json`, `yarn.lock`, `pnpm-lock.yaml`, `bun.lock`, `mix.lock`, `uv.lock`, `pubspec.lock`) alcanza a todos los proyectos que tiene debajo a distancia 1, con scope `workspace`, y sigue adelante desde ellos. Una raíz de workspace es un proyecto por sí misma solo cuando declara uno (`[package]` en Cargo, `app:` en mix, `[project]` en Python); un `package.json` en una raíz de workspace nunca lo es.
- **Los archivos inertes** no alcanzan nada: un cambio en la documentación (`.md`, `.mdx`, `.rst`, `.adoc`, `.txt`) no rompe ninguna compilación ni ningún test. No cuenta como un cambio en su proyecto, ni como un archivo de alcance desconocido. `.kimun.toml` puede declarar más:

  ```toml
  [impact]
  inert = ["scripts/**", "notebooks/**"]   # globs, relative to the repository
  ```

- **Los archivos fuera de todo proyecto** (workflows de CI, configuración compartida) se listan aparte. Su alcance es desconocido, no cero.

- **`--affected`** imprime los proyectos cuyas compilaciones y tests pide el diff, uno por línea, y nada más: los que cambiaron y los alcanzados. Si algún archivo modificado está fuera de todo proyecto, imprime **todos** los proyectos y explica por qué en stderr: saltarse una suite de tests es peor que ejecutar una de más. Lee solo el diff y los manifiestos, no el historial.
- Un repositorio con un solo proyecto recibe una línea que dice que este nivel no aplica, en vez de "0 reached".
- En `node_modules`, `vendor`, `testdata` y `.terraform` nunca se buscan manifiestos, ni en `deps`, `_build` y `target` (salvo que estén bajo `src`, `lib` o `app`, donde son parte del proyecto), ni tampoco en un directorio `fixtures` dentro de un directorio de tests. Una suite de extremo a extremo con su propio manifiesto (`test/e2e/package.json`) es un proyecto.

Límites:

- `mix.exs` es código y se lee como texto. Una dependencia cuya ruta se construye en tiempo de ejecución (`Path.expand(...)`, interpolación de strings, una lista generada) no se puede atribuir; el informe nombra el manifiesto y cuántas se le escaparon.
- De Python solo se lee `pyproject.toml`. Un proyecto que se declara en `setup.py` (que es código) o `setup.cfg` no se ve, ni una dependencia local escrita en `requirements.txt` (`-e ../lib`). Un `pyproject.toml` que solo configura herramientas, sin `[project]` ni `[tool.poetry]`, no es un proyecto. Los extras (`optional-dependencies`) son `optional`; los grupos de dependencias son `dev`.
- El acoplamiento entre ecosistemas no es visible: un cliente web y el servicio cuya API llama no tienen entre ellos ninguna dependencia de manifiesto.
- Un proyecto anidado en otro (`assets/package.json` dentro de una aplicación Phoenix) no tiene dependencia hacia el que lo contiene ni desde él, salvo que un manifiesto la declare.
- El grafo se lee del árbol de trabajo. Los archivos de un proyecto que el diff elimina o mueve ya no pertenecen a ningún proyecto: su alcance es desconocido, y los manifiestos que todavía lo nombran se informan como no leídos.

#### Blast radius: archivos fuente

Dentro de los proyectos que el cambio afecta: qué archivos fuente usan lo que cambió, y cuáles de ellos no ejercita ningún test. Es la pregunta "los tests del módulo que cambié pasan; ¿quién más lo llama?".

La primera línea es la respuesta en corto: cuántos archivos llaman a lo que cambió, y cuántos de ellos no tienen test. `Radius` es la cuenta de los archivos que llaman a lo que cambió, y de los que usan a esos. `Upper bound` es lo que sería sin saber qué funciones cambiaron.

```
Structural radius — source files that use what changed
──────────────────────────────────────────────────────────────────────────────
 1 file calls what changed, 1 of them with no test
 Changed: lib/booking/insights.ex
 Functions: arrange
 Radius: 1 of 6 source files (17%): 1 at distance 1
 Not in the radius: 1 that refer to the module without calling it
 Upper bound, whatever the function: 4 files (67%)

 Tests  Dependent
  none  lib/booking_web/controllers/insight_controller.ex
            calls Insights.arrange
  none  lib/booking/export.ex
            refers to the module without calling it
──────────────────────────────────────────────────────────────────────────────
No test reaches 1 of the files that call what changed; an integration test is probably missing:
  lib/booking_web/controllers/insight_controller.ex
No test in the change exercises a file that uses what changed.
1 more with no test use the module without a call that tells whether the change concerns them.
```

Cómo se mide:

- El grafo de dependencias de `km deps` se lee hacia atrás desde los archivos fuente que cambiaron. Cada import cuenta para el radio, incluidos los `type` y `deferred`: un cambio a un tipo rompe a quienes se verifican contra él, y un import diferido se ejecuta. Un test que importa un archivo solo por sus tipos no ejecuta nada de él, así que no lo protege.
- En Elixir el cambio se **acota a funciones**: las líneas que toca el diff dicen qué funciones cambiaron, y un cambio en una función privada se traslada a las públicas que llegan a ella con llamadas locales. Un archivo que usa el módulo cae entonces en uno de tres casos: **llama** a una función que cambió, **se refiere** al módulo sin llamarlo (un struct, un `import`, un `use` sin nada que leer), o solo llama a funciones que el cambio no toca, y no se lista. Un archivo que importa el módulo entero puede llegar a una función con una llamada que la lectura no ve, así que se refiere al módulo aunque las llamadas que se ven no se toquen. Cada archivo modificado se acota por separado. Fuera de las funciones, un `alias` o un `require` tocado no cambia ninguna (solo nombra lo que usan las funciones tocadas), y un atributo de módulo tocado cambia las funciones que lo leen, y las privadas pasan a las públicas como arriba. Cuenta cada línea de su valor, ocupe las que ocupe, y un atributo cuyo valor lo lee (`@all @codes ++ ["AR"]`) cambia con él. El informe nombra los atributos y quién los lee (`Attributes: @valid_countries (read by valid_countries)`). Un `use`, un `import`, un `defstruct`, un atributo que ninguna función lee, un atributo que el compilador o una biblioteca leen al compilar el módulo (`@derive`, `@behaviour`, `@before_compile`, `@primary_key`...) y las rutas de un router de Phoenix (`scope`, `pipe_through`, `get`...) pueden concernir a todas las funciones: ese archivo no se acota, cuenta cada uso de él, y el informe dice qué línea fue y por qué. Un archivo nuevo nunca se acota.
- En Python el cambio se acota a los **nombres de nivel superior** del módulo: sus funciones, clases y asignaciones. Un método tocado cambia su clase; un decorador pertenece a lo que decora; un nombre que usa a uno que cambió también cambia, sea privado o no, porque nada impide que otro archivo lo importe. Un archivo que usa el módulo llama a lo que cambió cuando toma uno de esos nombres: `from m import nombre`, `m.nombre` sobre un módulo que importa (también bajo su alias) o, después de `from m import *`, un nombre que luego menciona. Un módulo entregado como valor puede dar cualquiera de sus nombres. Uno importado sin que se lea nada en él solo se refiere al módulo. Los imports, el docstring, un `if` o un `try` que solo elige imports, y el bloque `if __name__ == "__main__":` no cambian ningún nombre. Cualquier otro código al margen izquierdo se ejecuta al importar el módulo y puede concernir a todos los nombres: el archivo no se acota. No se ven: los nombres alcanzados en tiempo de ejecución (`getattr`, un registro llenado por decoradores, `mock.patch("m.nombre")`), ni qué llamadores usan el método que cambió. Un nombre que un paquete reexporta se sigue a través de su `__init__.py`, una distancia más lejos.
- El **radio** parte en los archivos que llaman a lo que cambió y sigue a quienes los usan, archivo por archivo. Un archivo que solo se refiere al módulo, sin una llamada que lo aclare, se lista pero no prolonga el radio: a un schema lo nombra medio proyecto, y seguir todo eso no dice nada. Tampoco se cuentan los archivos que solo pasan por un dependiente que el cambio no toca. Después del primer paso sigue **funciones** en Elixir: un archivo queda alcanzado cuando una de sus funciones públicas llama a una función ya alcanzada, directamente o a través de las funciones privadas de su archivo, y solo esas funciones prolongan el radio. Donde no se conocen las funciones sigue archivo por archivo: otro lenguaje, un `import` sin `only:` o un `use`, un módulo nombrado sin una llamada (un router que lista controllers), una llamada fuera de toda función. Las llamadas se comparan por nombre, no por aridad, así que sigue siendo una estimación por arriba. `--max-distance N` detiene el radio a N archivos del cambio, y el informe lo dice (`stopped at distance N`). La **cota superior** es lo que sería el radio si contara cada uso de un archivo modificado, sea cual sea la función: en una base de código donde todo pasa por unos pocos contextos es la mayor parte del proyecto, y por eso el radio es el número que hay que leer.
- Lo que el cambio **elimina** también es un origen. Un archivo borrado se lee como era: queda alcanzado cada archivo que todavía lo usa, y cuenta cada uso (`deleted`). Un archivo Elixir cuyos módulos quedan todos definidos en otra parte después del cambio se movió, no se borró. Una función pública que desaparece de un archivo que sigue (un `def` de Elixir, un nombre de primer nivel en Python) cuenta entre las funciones que cambiaron, así que sus llamadores quedan expuestos. Los archivos que todavía usan lo eliminado se listan aparte, porque se rompen al aplicar el cambio: `N files still use what the change removes, and will break:`. Solo se ven los usos estáticos: `apply/3`, una función nombrada en tiempo de ejecución o un proyecto que no está en el repositorio se escapan.
- **Tests** dice cómo está protegido el dependiente. Un test rara vez nombra todo lo que ejercita (un controlador o una live view se prueban a través de su ruta, un helper a través de las vistas que lo usan), así que la protección viene en grados:

  | `Tests` | Protección | Cuándo |
  |---------|------------|------|
  | un número | directa | Esa cantidad de archivos de test se refieren a él, piden una ruta que él sirve, o están en el mismo lugar de la estructura de fuentes y tests (`lib/a/b.ex` y `test/a/b_test.exs`) |
  | `named` | por nombre | Un test lleva su nombre a un directorio de distancia (`live/page_live.ex` y `page_live_test.exs`), o el nombre del directorio en que está (`page_live/index.ex` y `page_live_test.exs`). Un test en el lugar de un archivo fuente es el test de ese archivo y no nombra a ningún otro: `app_test.exs` junto a `app.ex` no dice nada de los archivos de `app/` |
  | `users` | por quienes lo usan | No tiene test propio, pero un archivo que lo usa sí tiene uno |
  | `none` | ninguna | Ningún test llega a él |

  El soporte de tests (`test/support/`), la configuración y los scripts no son tests: una factory se refiere a todo y haría que todo pareciera protegido.
- Un archivo que llama a lo que cambió y al que ningún test llega está **desprotegido**: el cambio puede romperlo sin que ningún test lo note. Esa es la advertencia. Los dependientes se listan desde el menos protegido.
- **Los puntos de entrada** se distinguen del resto. Una tarea de línea de comandos o un script se ejecuta, no se usa: ningún test de otra cosa pasa por él, y pocos tienen uno propio. Sin test reciben una línea propia en lugar de la advertencia. Son los archivos bajo `mix/tasks/`, `management/commands/`, `bin/` y `scripts/` que ningún archivo fuente usa, más lo que declare `.kimun.toml`:

  ```toml
  [impact]
  entry_points = ["**/endpoint.ex"]   # globs, relative to the repository
  ```

- En Elixir, un test que pide una ruta protege al módulo que la sirve. Las rutas se leen del router de Phoenix del proyecto del test, con la ruta y el alias de cada `scope` que las rodea; `:id` coincide con un segmento cualquiera, y un segmento que el test escribe en tiempo de ejecución (`#{order.id}`) coincide solo con un parámetro de la ruta: pedir una orden no protege `/orders/new`.
- En Elixir, lo que un framework relaciona por convención cuenta como un uso. Un controlador de Phoenix usa las vistas que llevan su nombre (`PageController` y `PageJSON`, `PageHTML`, `PageView`), así que el test del controlador las protege. Un módulo usa los componentes que renderizan sus plantillas, ya sea que estén escritas en él con `~H`, guardadas en un archivo `.html.heex` a su lado (`page/index.ex` y `page/index.html.heex`) o en un directorio que lleva su nombre (`page_html.ex` y `page_html/home.html.heex`).


Se mide para los lenguajes cuyo grafo refleja el uso: C, C++, C#, Dart, Elixir, Go, Java, JavaScript/TypeScript, Kaikai, Python, Ruby y Rust. En Go la unidad es el paquete: un cambio en cualquiera de sus archivos alcanza a cada archivo que lo importa. En C y C++ un cambio en un archivo fuente alcanza a los archivos que incluyen su header. Solo se leen los proyectos que el cambio afecta; el repositorio completo cuando el alcance sobre los proyectos es desconocido.

Límites: un test en el mismo lugar, o que lleva el nombre de un archivo, puede no ejercitar la llamada que cambió, y uno que se refiere a un archivo puede simular con mocks lo que este llama: la columna dice que existe un test, no que cubre. `users` es más débil todavía: dice que algo que usa el archivo tiene tests. Los nombres de función se comparan sin aridad. Los módulos nombrados en tiempo de ejecución (`apply/3`, configuración) o generados por macros no se ven. Una petición se lee cuando su ruta está escrita en la llamada (`live(conn, ~p"/orders")`), no cuando viene de una variable o de un helper, y una ruta cuando está declarada en una sola línea.

#### Difusión

Qué tan disperso es el cambio.
 Kamei et al. encontraron que la difusión está entre los predictores más fuertes de un cambio que introduce defectos.

| Medida | Significado |
|---------|---------|
| Archivos modificados | Archivos agregados, modificados, renombrados o eliminados |
| Directorios | Directorios distintos que contienen un archivo modificado |
| Subsistemas | Directorios distintos de primer nivel (los archivos de la raíz forman uno más) |
| Líneas agregadas / eliminadas | Los archivos binarios no cuentan líneas |
| Entropía | Entropía de Shannon de las líneas modificadas sobre los archivos, dividida por su máximo: `0` cuando un solo archivo contiene todas las líneas modificadas, `1` cuando todos los archivos contienen la misma cantidad |

#### Radio lógico

Archivos que suelen cambiar con los archivos del diff y que **no** están en él: un cambio que puede haberse olvidado. Detecta el acoplamiento que el código no declara: tests, configuración, migraciones.

```
Confidence = shared_commits / commits of the changed file
```

Un archivo se informa cuando algún archivo modificado alcanza `--min-confidence` con al menos `--min-shared` commits compartidos. La confianza es direccional, a diferencia de la fuerza de `km tc`: un archivo que cambió tres veces, siempre junto a uno que cambió cien veces, tiene fuerza 1.0, pero hace falta en el 3% de los cambios del otro.

- El historial termina en el merge base: los commits del diff nunca son evidencia de sí mismos.
- Los commits que tocan más de `--max-changeset` archivos se ignoran, y el informe dice cuántos fueron: un reformateo o un renombre en todo el proyecto relaciona sus archivos entre sí por accidente.
- Un archivo modificado sin historial (nuevo, o fuera de `--since`) no predice nada. Se lista aparte, para que su silencio no se lea como "sin impacto".
- Los archivos que ya no existen no se informan.
- Los archivos de test siempre son parte del análisis: un test que suele cambiar con el código es un cambio que conviene esperar.

Opciones:

| Flag | Descripción |
|------|-------------|
| `--since-ref REF` | Ref de git contra la que se compara, p. ej. `origin/main`, `HEAD`. Obligatoria salvo que se indique `--diff` o `--pr` |
| `--until-ref REF` | Mide hasta esta ref en lugar del árbol de trabajo (necesita `--since-ref`) |
| `--diff FILE` | Mide un parche en formato git; `-` lee de stdin |
| `--pr NUMBER` | Mide un pull request de GitHub; requiere `gh` instalado y autenticado |
| `--since DURATION` | Considera solo el historial desde este momento (p. ej. `6m`, `1y`, `30d`) |
| `--min-confidence F` | Confianza mínima para informar un archivo faltante (por defecto: `0.5`) |
| `--min-shared N` | Mínimo de commits compartidos para informar un archivo faltante (por defecto: `3`) |
| `--max-changeset N` | Ignora como evidencia los commits que tocan más de N archivos (por defecto: `30`) |
| `--max-distance N` | Sigue el radio estructural a lo más N archivos desde el cambio (por defecto: sin límite) |
| `--affected` | Imprime solo los proyectos que cambiaron y los alcanzados, uno por línea |
| `--fail-on-stale-docs` | Termina con código 1 si no se actualizó un documento que cubre o nombra un archivo cambiado |
| `--http` | Agrega el nivel HTTP: las rutas que el cambio elimina o cambia, y las llamadas de clientes que las piden (heurístico) |
| `--top N` | Muestra solo los N primeros archivos faltantes (por defecto: 20) |
| `--format {table,json,short,terse,github,codeclimate}` | Formato de salida (por defecto: table). `github` y `codeclimate` anotan los documentos que quedaron atrás |

Ejemplo de salida:

```
Change Impact — diff against main

Blast radius — projects reached through their manifests
──────────────────────────────────────────────────────────────────────────────
 Single project (.): no other project to reach; this level does not apply.
──────────────────────────────────────────────────────────────────────────────

Diffusion
  Files changed           5
  Directories             3
  Subsystems              2
  Lines added           120
  Lines deleted          30
  Entropy              0.82  (0 = one file holds the change, 1 = evenly spread)

Logical radius — files that usually change with this diff and are not in it
──────────────────────────────────────────────────────────────────────────────
 Missing file      Confidence   Shared  Changes with
──────────────────────────────────────────────────────────────────────────────
 src/tc/report.rs        0.80     8/10  src/tc/mod.rs (+1 more)
 README.md               0.50     6/12  src/cli.rs
──────────────────────────────────────────────────────────────────────────────
No history before the diff (new or never committed): src/impact/mod.rs
Generated files ignored: 1
```

Cuando las filas son demasiado anchas para una tabla (rutas largas), cada archivo faltante se lista en una línea propia con su evidencia debajo.

#### Documentación que quedó atrás

Los documentos que describen lo que tocó el cambio y no se actualizaron con él: la nota de una base de conocimiento, el runbook, las instrucciones de un agente que engañarán a quien las siga después. Cada documento se encuentra por la más fuerte de tres señales:

| Señal | El documento describe un archivo cambiado cuando |
|-------|--------------------------------------------------|
| `declared` | lo dice: `covers:` en su front matter (`covers: ["apps/payments/**", lib/billing/invoice.ex]`), o `[docs] covers` en `.kimun.toml` le asigna el archivo |
| `referenced` | nombra el archivo, como [`km docs refs`](#km-docs-refs----referencias-muertas-en-la-documentación) lee las referencias: un link, o una ruta en un code span, entera o por su final (`deps/graph.rs`), o un directorio de dos nombres o más sobre él (`lib/billing/`). Cuando el cambio borró o movió el archivo nombrado, la referencia además quedó muerta: `names it, now gone` |
| `co_changed` | la historia dice que suele cambiar con el archivo (el radio lógico, que entonces deja los documentos a este bloque) |

Un documento que el cambio toca está al día. Los changelogs (`CHANGELOG`, `CHANGES`, `HISTORY`) registran lo que fue y nunca se listan, ni los globs de `[docs] ignore`, como los registros de decisiones. Se leen los documentos Markdown (`.md`, `.mdx`, `.markdown`), tal como quedan después del cambio.

```
Documentation — documents that describe what changed and were not updated
──────────────────────────────────────────────────────────────────────────────
 Document                Describes                     Why
──────────────────────────────────────────────────────────────────────────────
 kb/payments/refunds.md  apps/payments/lib/refund.ex   covers apps/payments/**
 kb/architecture.md      lib/billing/invoice.ex (+1)   names it (line 42)
 docs/billing/README.md  lib/billing/invoice.ex        changed together 7 of 9 times
──────────────────────────────────────────────────────────────────────────────
```

`--fail-on-stale-docs` termina con código 1 cuando quedó atrás un documento `declared` o `referenced`; la historia sola no hace fallar. `--format github` anota cada archivo cambiado con el documento a actualizar (un warning, un notice para `co_changed`), y `--format codeclimate` da lo mismo para GitLab.

#### Copias de valores cambiados

Algunos valores se mantienen a mano: una lista de códigos de país, un mapa de zonas horarias, los estados de una orden, copiados en otro proyecto "en sincronía" con el primero. Cuando el cambio modifica un grupo así, se busca en el resto del repositorio la copia que dejó atrás. Un **grupo** es una serie de líneas seguidas que tienen valores literales: strings entre comillas sin interpolación, las palabras de un sigil de palabras de Elixir (`~w(CL PE)`), átomos (`:pending` calza con `"pending"`) y números; se dejan fuera los valores de un carácter, la puntuación y las palabras comunes (`true`, `nil`, `ok`, `id`...). El grupo del cambio se lee como queda después del cambio, así que cuenta cada línea suya, no solo las tocadas; los valores que el cambio agregó y quitó dicen cómo era antes.

Se busca un grupo de al menos 3 valores antes del cambio. Un grupo en otra parte, fuera del cambio y de los documentos, es una copia cuando tiene al menos el 60% de esos valores (4 como mínimo, o todos cuando el grupo tiene menos) y todavía le falta un valor que el cambio agregó o conserva uno que quitó. Un comentario en las tres líneas sobre él que diga que refleja el archivo cambiado (`mirrors`, `copy of`, `keep in sync`, `same as`...) y lo nombre (el nombre del archivo sin extensión o un módulo que define) lo pone primero: `says it mirrors it`.

```
Copies of changed values — groups outside the change that hold the old ones
──────────────────────────────────────────────────────────────────────────────
 apps/billing/lib/codes.ex:3  4 of 5 values of apps/geo/lib/countries.ex:2, says it mirrors it
            lacks US
──────────────────────────────────────────────────────────────────────────────
Matched by their values alone: a hint, not a proof.
```

El resto del repositorio se lee solo cuando el cambio modifica un grupo de tamaño suficiente. No se ven los valores construidos en tiempo de ejecución ni los guardados con otros nombres (`"Chile"` por `"CL"`).

#### Nivel HTTP

Con `--http`, `km impact` sigue el cambio entre servicios que hablan por HTTP, donde ni los manifiestos ni las llamadas los relacionan: un proyecto sirve una ruta y otro la llama con un cliente. Es heurístico, y el informe lo dice.

- Las **rutas** se leen de los routers de Phoenix, con la ruta y el alias de cada `scope`, el verbo (`live` es un `get`, `resources` las siete rutas que declara) y la acción detrás de cada una. Una ruta queda **removed** cuando el router ya no la declara, **changed** cuando su línea se reescribió o cambió el módulo o la acción detrás, y **action** cuando el cambio afecta a la acción del controller que la sirve (las funciones a las que el radio estructural lo acotó; todas las acciones cuando el archivo no se pudo acotar).
- Las **llamadas de clientes** se leen de cada archivo del repositorio fuera de los tests: Tesla (`Tesla.get`, o un `get` suelto en un módulo que hace `use Tesla`), Req (`url:` o el primer literal), Finch (`Finch.build(:get, url)`) y HTTPoison en Elixir, `fetch` y `axios` en JavaScript y TypeScript, `requests` y `httpx` en Python. La ruta es el literal que recibe la llamada: se quitan el esquema y el host, una interpolación o un `{placeholder}` es un parámetro, y también lo es una URL base escrita en tiempo de ejecución (`"#{base}/v1/items"` pide `/v1/items`).
- Una llamada **pide una ruta** cuando su verbo calza (o no dice ninguno) y su ruta coincide con el final de la ruta servida, segmento por segmento, y un parámetro de cualquiera de los dos lados calza con cualquier segmento: el resto de la ruta puede estar en la URL base del cliente, que guarda la configuración. Una llamada de un solo segmento debe coincidir con la ruta entera. Cada llamador dice su proyecto, si pide la ruta completa, y si hay un test con el nombre de su archivo.
- Las llamadas cuya ruta se arma en tiempo de ejecución (`Req.get!(url: path)`) no se pueden comparar: se cuentan como **desconocidas**, no se descartan.

```
HTTP level — client calls to the routes the change removes or changes
──────────────────────────────────────────────────────────────────────────────
 removed  GET /api/v1/items  ShopWeb.ItemController.index (apps/shop/lib/shop_web/router.ex:5)
          apps/billing/lib/shop.ex:2  Req, billing, no test
 action   GET /api/v1/items/:id  ShopWeb.ItemController.show (apps/shop/lib/shop_web/router.ex:5)
          apps/billing/lib/shop.ex:3  Req, billing, asks for /v1/items/:param, no test
──────────────────────────────────────────────────────────────────────────────
Matched by method and the end of the path, over 3 client calls: a heuristic.
Unknown: 1 calls build their path at run time: apps/billing/lib/shop.ex:4
```

Sin `--http` no se lee nada de esto, y el JSON da `http: null`.

#### Salida JSON, para herramientas y LLM

`--format json` lleva todo lo que muestra la tabla, y las listas que la tabla recorta. Un agente que revisa un cambio puede leerlo en este orden:

```bash
km impact --since-ref origin/main --format json
```

| Campo | Significado |
|-------|---------|
| `source` | El cambio medido: `diff against main`, `PR #12`, `patch from stdin` |
| `structural.functions` | Funciones que el cambio afecta (las públicas en Elixir, los nombres de nivel superior en Python), sobre los archivos que permiten saberlo; `null` cuando ninguno se pudo acotar |
| `structural.narrowing[]` | Por archivo modificado: `functions`, o `null` con la razón (`reason`) por la que cuenta cada uso de él y su causa (`cause`), un código que no cambia entre versiones (`new_file`, `deleted`, `language`, `no_lines`, `outside`, `compile_time`, `unread`, `routes`); `attributes` (`name`, `read_by`) cuando atributos de módulo tocados sumaron funciones |
| `structural.direct[]` | Cada archivo que usa un archivo modificado: `file`, `exposure` (`calls`, `refers`, `elsewhere`), `protection` (`direct`, `named`, `users`, `none`), `calls`, `tests`, `tests_in_diff`, `entry_point` |
| `structural.unprotected[]` | Archivos que llaman a lo que cambió y a los que ningún test llega, ni siquiera a través de lo que los usa: ahí falta un test de integración |
| `structural.untested_entry_points[]` | Tareas de línea de comandos y scripts que llaman a lo que cambió y no tienen test; no se cuentan como desprotegidos |
| `structural.unknown_without_tests[]` | Archivos que usan el módulo modificado sin una llamada que lo aclare, y que no tienen test |
| `structural.change_tests_a_dependent` | Si un test del cambio protege un archivo que usa lo que cambió |
| `structural.radius` | `files`, `source_files` y `share` (de 0 a 1): el radio como número |
| `structural.reach[]` | Los archivos del radio, por `distance` |
| `structural.cut_at` | La distancia en que `--max-distance` detuvo el radio, cuando quedaban archivos más allá; `null` si no |
| `structural.upper_bound` | Archivos alcanzados si contara cada uso de un archivo modificado, sea cual sea la función |
| `structural.removed[]` | Lo que el cambio elimina, `file` y `function` (`null` cuando se borra el archivo), con los `callers` que todavía lo usan: `file`, `calls`, `protection` |
| `projects.changed[]`, `projects.reached[]` | Proyectos que contienen un archivo modificado, y los alcanzados, cada uno con `origin`, `distance`, `via`, `scope` |
| `projects.affected[]` | Proyectos cuyas compilaciones y tests pide el cambio (lo que imprime `--affected`) |
| `projects.outside[]` | Archivos modificados que no pertenecen a ningún proyecto: su alcance es desconocido |
| `projects.inert[]` | Archivos modificados que no alcanzan nada: documentación, y lo que `.kimun.toml` declara inerte |
| `diffusion` | Archivos, directorios, subsistemas, líneas y entropía del cambio |
| `logical_radius.missing[]` | Archivos que suelen cambiar con el cambio y no están en él, con cada uno de los archivos que los predicen; los documentos van a `documentation` |
| `documentation.stale[]` | Documentos que quedaron atrás: `document`, `signal` (`declared`, `referenced`, `co_changed`), `describes[]`, y `covers`, `line` y `gone`, o `shared_commits`, `commits` y `confidence` |
| `copies.copies[]` | Grupos de valores que parecen una copia que el cambio dejó atrás (`copies.heuristic` siempre es true): `file`, `line`, `of`, `of_line`, `matched`, `missing` (agregados por el cambio, ausentes aquí), `kept` (quitados por el cambio, todavía aquí), `mentions` |
| `http` | Con `--http`: `routes[]` (`verb`, `path`, `router`, `line`, `change`: `removed`, `changed` o `action`, `serves`, `callers[]` con `file`, `line`, `client`, `path`, `project`, `exact`, `tested`), `unresolved[]` (llamadas cuya ruta se arma en tiempo de ejecución), `calls`, `heuristic`; `null` en otro caso |

`km ai` expone el comando a un LLM como la herramienta `km_impact`, y la skill que instala `km ai skill` lo documenta.

`Shared` se lee como commits compartidos sobre los commits del archivo modificado.
 `(+1 more)` significa que otro archivo modificado predice el mismo archivo faltante; `--format json` los lista todos. `--format terse` imprime el número de archivos faltantes.

**Aviso:** los archivos se siguen a través de los renombres detectados en el historial de git, con el nombre que tienen donde termina el historial; un movimiento que deja el contenido como estaba no es evidencia. Un archivo renombrado en el propio diff se busca con su ruta anterior, el nombre que tiene donde termina el historial. Un renombre se detecta por cuán similar queda el archivo: un cambio de nombre acompañado de una reescritura extensa puede pasar inadvertido.

### `km churn` -- Análisis de churn

Mide la frecuencia de cambio pura por archivo a partir del historial de git (solo la cantidad de commits, sin ponderar por complejidad). Identifica los archivos que más se modifican: un churn alto sin una mejora de calidad que lo acompañe es una señal de mantenimiento.

La tasa son los commits por mes desde el primer commit del archivo hasta hoy, o desde el inicio de la ventana de `--since` hasta hoy, con un mínimo de un mes. Una ráfaga de commits de hace tiempo se reparte en el tiempo transcurrido desde entonces, así que no supera a un archivo que sigue cambiando. HIGH es más de 4 al mes, MEDIUM desde 1, LOW por debajo.

```bash
km churn [path]
```

Opciones:

| Flag | Descripción |
|------|-------------|
| `--top N` | Filas de la tabla (por defecto: 20); el JSON lista todos los archivos salvo que se indique `--top` |
| `--sort-by METRIC` | Ordena por `commits` (por defecto), `rate` (commits por mes) o `file` |
| `--since DURATION` | Considera solo los commits desde este momento (p. ej. `6m`, `1y`, `30d`) |
| `--format {table,json,short,terse}` | Formato de salida (por defecto: table) |

Ejemplo de salida:

```
Code Churn — Change Frequency
──────────────────────────────────────────────────────────────────────────────
 File                     Language  Commits   Rate/mo   First Seen   Last Seen
──────────────────────────────────────────────────────────────────────────────
 src/main.rs                  Rust       18      3.2    2025-01-10  2026-03-28
 src/loc/counter.rs           Rust        7      1.3    2025-01-10  2026-02-14
 src/dups/detector.rs         Rust        7      1.2    2025-02-01  2026-02-20
──────────────────────────────────────────────────────────────────────────────
```

### `km smells` -- Detección de code smells

Detecta problemas comunes de calidad del código por archivo con heurísticas basadas en texto (no requiere AST). Solo se analizan los lenguajes que tienen marcadores de complejidad (el mismo conjunto que `km cycom`: Rust, Python, JS/TS, C/C++, Go, etc.).

```bash
km smells [path]
```

#### Tipos de smell

| Smell | Descripción |
|-------|-------------|
| `long_function` | El cuerpo de la función supera `--max-lines` (por defecto: 50) |
| `long_params` | La función tiene más de `--max-params` parámetros (por defecto: 4) |
| `todo_debt` | TODO, FIXME, HACK, XXX o BUG en líneas de comentario |
| `magic_number` | Literales numéricos sueltos en el código, salvo 0, 1, 2, -1 y los valores que ya tienen nombre |
| `commented_code` | Dos o más líneas de comentario consecutivas con patrones que parecen código, fuera de la documentación |

- **`long_params`** cuenta los parámetros de la lista que sigue al nombre de la función (no son esa lista el receptor de Go ni la llamada a la que se pasa una función), separados por sus comas de nivel superior: las comas dentro de argumentos de tipo (`Node<K, V>`), patrones (`%{...}`, `<<...>>`), literales y llamadas anidadas no separan nada.
- **`magic_number`** deja fuera las declaraciones, con cualquier modificador antes de la palabra clave (`private static final`, `public const`), las asignaciones a nombres en mayúsculas (`MAX_RETRIES = 5`) y los datos que abre una declaración: los miembros de un `enum`, un bloque `const (...)` de Go, los elementos de una tabla, las alternativas de una unión `type`. Un literal que es el valor de una clave (`connect: 3`, `"MAX": 4093`) o el valor por defecto de un parámetro también tiene nombre. El cuerpo de una función declarada con una de esas palabras clave (`export function`, `static int f() {`) se sigue revisando.
- **`commented_code`** deja fuera la documentación, donde el código es un ejemplo: las líneas `///` y `//!`, los bloques `/** */` y `/*! */` (JSDoc, Javadoc, doctests de Rust, documentación XML de C#) y un comentario de documentación de Go con un ejemplo indentado con tabulación justo encima de una declaración.

Opciones:

| Flag | Descripción |
|------|-------------|
| `--top N` | Filas de la tabla (por defecto: 20); el JSON lista todos los archivos salvo que se indique `--top` |
| `--max-lines N` | Máximo de líneas del cuerpo de una función antes de marcarla (por defecto: 50) |
| `--max-params N` | Máximo de parámetros antes de marcarla (por defecto: 4) |
| `--files FILE` | Analiza solo estos archivos (se puede repetir). Útil para scripts |
| `--since-ref REF` | Analiza solo los archivos modificados desde esta ref de git (p. ej. `origin/main`, `HEAD~1`). Ideal para CI |
| `--format {table,json,short,terse,github,codeclimate}` | Formato de salida (por defecto: table). `github` emite anotaciones de GitHub Actions; `codeclimate` (alias: `gitlab`) emite JSON de CodeClimate para GitLab Code Quality |

La tabla desglosa por tipo la cantidad de smells de cada archivo, con una columna por tipo de smell (`magic`, `long`, `param`, `todo`, `comm`) y un total por columna en el pie.

Ejemplo de salida:

```
Code Smells
──────────────────────────────────────────────────────────────────────
 File                            Total  magic  long  param  todo  comm
──────────────────────────────────────────────────────────────────────
 src/loc/counter.rs                 12      7     1      0     4     0
 src/main.rs                         6      2     0      0     4     0
 src/dups/detector.rs                3      0     2      1     0     0
──────────────────────────────────────────────────────────────────────
 Total (3 files)                    21      9     3      1     8     0
```

### `km deps` -- Análisis del grafo de dependencias

Analiza las dependencias internas entre módulos leyendo las sentencias import/use/require. Construye un grafo dirigido del acoplamiento entre archivos y detecta ciclos con el algoritmo SCC de Tarjan.

```bash
km deps [path]
```

Soporta Elixir (cada módulo al que el código se refiere, con el `alias` deshecho; mira las notas más abajo), Rust (cada ruta que nombra un módulo del workspace: `use`, `crate::`, `super::`, un módulo hijo; mira las notas más abajo), Python (`import` y `from … import`, absolutos y relativos; mira las notas más abajo), JavaScript/TypeScript (`import`, `export … from`, `require` e `import()`, relativos o a través de los alias de `tsconfig.json` y de los paquetes del workspace; mira las notas más abajo), Go (imports de los paquetes del repositorio, según la ruta de módulo de cada `go.mod`; mira las notas más abajo), C y C++ (`#include`, como lo encuentra un compilador; mira las notas más abajo), Java (las clases que nombra un archivo, a través de su paquete y de sus imports; mira las notas más abajo), C# (los tipos que nombra un archivo, a través de sus namespaces y de sus directivas `using`; mira las notas más abajo), Ruby (`require_relative`, `require` según el load path, y las constantes que nombra un archivo, como las carga Rails; mira las notas más abajo), Dart (`import`, `export` y `part`, relativos o a través de los paquetes del repositorio; mira las notas más abajo) y Kaikai (`import a.b.c`, incluidas las formas `as` y `.{…}`). Las dependencias externas (crates, paquetes de npm, headers del sistema, la biblioteca estándar de Kaikai) se ignoran. Con `--kind infra` entra también Terraform: un archivo que llama a un módulo local (`source = "../modules/network"`) usa cada archivo `.tf` de ese directorio, como un import de Go usa un paquete, y una fuente local que no lleva a ningún módulo queda sin resolver.

Los archivos en cualquier otro lenguaje quedan fuera del grafo, en vez de listarse con cero dependencias. El pie de la tabla, el arreglo `unsupported` de la salida JSON y el campo `unsupported:N` del formato short dicen cuántos archivos se omitieron, así que "no medido" nunca se muestra como "sin dependencias".

Algunos imports no cargan un módulo cuando se carga el que importa: un `import type` de TypeScript (y `import { type A }` cuando todos los nombres son tipos, y `export type … from`) y un import de Python bajo `if TYPE_CHECKING:` toman solo tipos, y un import de Python dentro de una función o un `import()` dinámico se ejecuta después. Se quedan en el grafo, marcados `type` o `deferred`, y cuentan en fan-in y fan-out, porque igual son acoplamiento, pero quedan fuera de la detección de ciclos: un ciclo es un conjunto de archivos que se necesitan entre sí para cargarse. El pie de la tabla los cuenta (`Imports left out of cycles: …`), y el JSON da `type_fan_out` y `deferred_fan_out` por archivo, que son parte de `fan_out`, y `type_edges` y `deferred_edges` en total.

Un import que tiene la forma de un archivo del proyecto pero no resuelve a ninguno se reporta, para que una arista que falta no se lea como ausencia de dependencia: un `#include` entre comillas que no es un header del sistema (a menudo un archivo generado al compilar), un especificador relativo de JavaScript o TypeScript que nombra un script, un import relativo de Python, un import de Go dentro de un módulo del repositorio, una URI de Dart relativa o de un paquete del repositorio. Los paquetes externos nunca se listan. El pie de la tabla los cuenta (`Unresolved internal imports: N in M files`), el JSON los lista por archivo en `unresolved` y los cuenta en `unresolved_count`, y el formato short da `unresolved:N`. Rust, Elixir, Java, C# y Kaikai nombran módulos y tipos en vez de archivos, donde nada distingue un nombre interno de uno externo, así que no reportan ninguno.

El JSON lista las aristas en `edges`, cada una como `{"from", "to", "kind"}`, con `kind` igual a `load`, `compile`, `deferred` o `type`: las que salen de los archivos listados, así que `--top` y `--cycles-only` las acotan igual que a `files`.

Notas sobre Elixir:

- Las dependencias son entre módulos, y la mayoría no necesita import, así que cada nombre de módulo en el código cuenta como una referencia: llamadas, structs, `use`, `import`, `require`, `@behaviour`, `defimpl`. Los comentarios, strings, heredocs y sigils se apartan primero, así que un doctest no es una dependencia.
- El `alias` se deshace, incluidas las formas con `as:`, agrupadas y de varias líneas, y `__MODULE__`. La sentencia en sí no es un uso.
- Los `defmodule` anidados reciben el nombre del módulo que los contiene, que se deduce de la indentación tal como la deja `mix format`.
- Un módulo definido en varios archivos (proyectos hechos a partir de una misma plantilla) se resuelve al archivo más cercano al que se refiere a él.
- Los comentarios y los literales no contienen referencias, pero el código que un string interpola sí: `"Total: #{Orders.total(order)}"` usa `Orders`.
- Un controlador de Phoenix usa las vistas que llevan su nombre (`PageController` y `PageJSON`, `PageHTML`, `PageView`), y un módulo usa los componentes que renderizan sus plantillas `~H`.
- `mix.exs`, `.formatter.exs` y los scripts de un directorio `config` configuran el build: quedan en el grafo sin dependencias, y los módulos que nombran (`groups_for_modules`, `config :app, App.Endpoint`) o definen (`App.MixProject`) no generan aristas.
- `use Foo, :nombre` ejecuta `Foo.nombre` y `use Foo` ejecuta `Foo.__using__`. Cuando `Foo` es un módulo del proyecto, el código de esa función, y de las funciones que inserta con `unquote(ayudante())`, se lee como si estuviera escrito en quien lo usa: sus alias, imports y referencias son de quien lo usa. Una live view que hace `use MyAppWeb, :live_view` usa `MyAppWeb.CoreComponents` y los `Layouts` que nombra, tal como lo ve el compilador. El quote se lee entero, tome la rama que tome la macro.
- `import Foo, only: [bar: 1]` llama a `Foo.bar`. Sin `only:`, una llamada sin módulo (`bar(x)`, `&bar/1`, `<.bar>` en una plantilla) que el archivo no define llama a la función de ese nombre de cada módulo del proyecto que importa.
- Un uso que el archivo necesita para compilar se marca `compile`: un `use`, y una llamada a una macro (`defmacro`, `defguard`) del proyecto, porque el compilador la expande en quien la llama. Lo que contiene un bloque `quote` se compila donde se llama la macro, así que no es un uso `compile` del archivo que lo escribe; lo que inyecta un `use` se compila en el usuario. Un `import` o un `require` por sí solo recompila el archivo solo cuando cambian las exportaciones del módulo (`mix xref` lo llama `export`), así que es un uso común. Un uso `compile` cuenta en los ciclos; el pie de la tabla los cuenta (`Compile-time uses …`), y el JSON da `compile_fan_out` por archivo y `compile_edges` en total. Una función llamada en el cuerpo de un módulo, fuera de toda función (`plug Plug.Static, only: MyAppWeb.static_paths()`), también se ejecuta al compilar, y no se detecta.
- No se ven: los módulos nombrados en tiempo de ejecución (`apply/3`, configuración), los generados por macros, y los que un router de Phoenix nombra bajo el alias de un `scope`. Las funciones se distinguen por nombre, no por aridad.

Notas sobre Rust:

- Una dependencia es una ruta: `use crate::git::GitRepo`, una ruta calificada `super::analyzer::run(x)`, una llamada sobre un módulo hijo (`report::print(x)`). Se leen los grupos, `as`, `self`, los globs y los `use` de varias líneas. `mod x;` solo dice dónde vive un módulo y no agrega relación.
- Cada crate es un árbol de módulos que crece desde su raíz (`src/lib.rs`, `src/main.rs`, un archivo de `src/bin`, `tests`, `examples` o `benches`, `build.rs`) por sus declaraciones `mod`, incluido `#[path]`. Una ruta lleva al archivo del módulo más profundo que nombra: el ítem puede estar definido ahí o solo reexportado. Un módulo declarado dos veces bajo `#[cfg]` opuestos, con un `#[path]` cada uno, lleva a ambos archivos.
- Un crate reexportado bajo un nombre (`pub extern crate grep_printer as printer`, `pub use grep_printer as printer`) se sigue: `grep::printer::Stats` lleva a la librería de `grep-printer`, y la fachada la usa.
- Los demás targets de un paquete llegan a su librería por el nombre (`my_app::orders` desde `tests/` o `main.rs`), y también los otros crates del workspace. El nombre sale de `[package] name`, con `-` leído como `_`.
- Un tipo usa los archivos que tienen sus bloques `impl`, porque lo que definen se alcanza a través del tipo.
- Para `km impact`, un archivo con funciones `#[test]` tiene un test propio; un archivo de `tests/` que las tiene, o un módulo `tests.rs`, es un test. Lo que un paquete ejecuta (`src/main.rs`, `src/bin`, `examples`, `benches`, `build.rs`) es un punto de entrada.
- Los comentarios, los strings y `$crate` dentro de una macro no nombran nada.
- No se ve: lo que una macro genera o nombra, `include!`, una librería con `[lib] path` o `name` propios, una dependencia renombrada en `Cargo.toml`, y los módulos detrás de `cfg`, que cuentan todos. Un uso hecho solo desde un módulo de tests en el mismo archivo igual convierte al archivo en dependiente. Un test que ejecuta el binario (`assert_cmd`, `CARGO_BIN_EXE_*`) no nombra ningún archivo, así que no protege a ninguno. Dos paquetes con el mismo nombre en un repositorio no se distinguen.

Notas sobre Python:

- Se lee cada `import a.b` y `from a.b import c`, donde sea que esté escrito: en una función, bajo `if TYPE_CHECKING:`, en varias líneas entre paréntesis o con una barra invertida. Uno escrito en un docstring o en un comentario no es un import. Dónde está escrito se lee por la indentación: bajo `if TYPE_CHECKING:` (o `if typing.TYPE_CHECKING:`) es `type`, en una función (`def`, `async def`, un método) es `deferred`, y en cualquier otra parte carga, incluidos el cuerpo de una clase y el `else:` de `if TYPE_CHECKING:`. Ninguno de los dos primeros forma un ciclo.
- Una ruta con puntos nombra `a/b.py` o el paquete `a/b/__init__.py`; un stub (`.pyi`) vale por un módulo sin fuente. Solo se usa el módulo más profundo: `import a.b.c` no agrega arista hacia `a/__init__.py`.
- En `from a.b import c`, `c` es el submódulo `a/b/c.py` cuando ese archivo existe, y si no, un nombre que `a.b` define.
- Un import relativo parte del paquete del archivo que importa, un nivel más arriba por cada punto adicional.
- Un import absoluto se busca desde cada directorio sobre el archivo que importa que no sea él mismo un paquete (no tiene `__init__.py`), del más cercano al más lejano, y desde el directorio `src` bajo cada uno. Eso cubre un proyecto que se ejecuta desde su raíz, un layout `src` con `tests/` al lado, y varios proyectos en un repositorio. Después vienen las raíces que declara el `pyproject.toml` más cercano por encima: donde el backend de build encuentra los paquetes (`where` y `package-dir` de setuptools, `packages` de Poetry, `sources` y `packages` de Hatch, `python-source` de maturin, `package-dir` de PDM, `module-root` de uv) y lo que agrega pytest (`pythonpath`). Lo que no se encuentra bajo ninguno es externo: la biblioteca estándar, los paquetes instalados.
- Para `km impact`, `test_*.py`, `*_test.py` y `tests.py` son tests, y `conftest.py` es soporte de tests, que no protege nada; `__main__.py`, `setup.py` y `manage.py` son puntos de entrada, igual que lo que está bajo `management/commands`.
- No se ven: los módulos nombrados en tiempo de ejecución (`importlib`, `__import__`, los settings de Django e `INSTALLED_APPS`), las raíces agregadas en tiempo de ejecución (`sys.path`, `PYTHONPATH`, un archivo `.pth`) o declaradas en `setup.py`, `setup.cfg` o `pytest.ini`, y un paquete namespace repartido en varias raíces. Un nombre que un paquete reexporta lleva a su `__init__.py`, y de ahí al módulo que lo define.

Notas sobre Go:

- Un import nombra un paquete, y un paquete es un directorio: el import depende de cada archivo `.go` que esté directamente dentro, no de los que están en sus subdirectorios, que son otros paquetes. No se lee en qué archivo está lo que se usó, así que el fan-out cuenta archivos: un import de un paquete de 17 archivos suma 17.
- Los imports se leen del código: uno escrito en un comentario o en un string, como el programa de ejemplo del comentario de un paquete, no es un import. Un paquete no puede importarse a sí mismo, así que un import del directorio del propio archivo no agrega arista, salvo que el archivo sea un paquete de test externo.
- Los archivos de test (`_test.go`) no son parte de lo que un paquete ofrece, ni tampoco los que la herramienta ignora (`_x.go`, `.x.go`). Un test en un paquete de test externo (`package store_test`) que importa su propio paquete depende de los archivos que tiene al lado.
- Se lee cada `go.mod` bajo el directorio analizado, así que los módulos de un repositorio con varios se resuelven cada uno desde su propio directorio, con o sin `go.work`. Un import de la ruta del módulo misma es el paquete en la raíz del módulo.
- Los archivos de un mismo paquete se usan entre sí sin importarse, así que no hay aristas entre ellos. El grafo de imports es, por lo tanto, una cota inferior de las dependencias reales.
- No se ven: las restricciones de compilación (`//go:build`, nombres de archivo como `x_linux.go`), así que un archivo que queda fuera de una compilación cuenta igual, ni los paquetes bajo `vendor/`.
- Un import bajo la ruta de un módulo del repositorio que no nombra ningún directorio con un paquete se reporta como no resuelto.

Notas sobre JavaScript/TypeScript:

- Solo se leen las formas de import: `import … from`, un `import '…'` solo, `export … from`, `require('…')`, `import('…')` e `import x = require('…')`, varias en una línea o en varias líneas. Cualquier otro string no es un import, así que una ruta que se pasa a `fs.readFile` o a `path.resolve` no es una dependencia.
- Un especificador relativo se resuelve desde el archivo que importa, probando las extensiones de JavaScript y TypeScript y el `index` de un directorio. Un `.js` que no existe nombra su fuente en TypeScript (`./a.js` es `a.ts`), y una query como el `?raw` de Vite nombra el mismo archivo.
- Cualquier otro especificador pasa primero por los `paths` del `tsconfig.json` o `jsconfig.json` más cercano por encima del archivo que importa, y gana el patrón más específico; después, por su `baseUrl`. Se sigue `extends` dentro del repositorio, y un directorio cuyo config principal no tiene alias toma los de los otros que están a su lado (`tsconfig.app.json`). Se aceptan comentarios y comas finales.
- Después, un especificador puede nombrar un paquete del repositorio, por el `name` de su `package.json`: `@acme/ui` lleva a su punto de entrada (`source`, `module`, `main`, `types`, `exports`, leídos desde `src` cuando apuntan a un directorio de build, o si no `src/index`), y `@acme/ui/button` a ese archivo del paquete o de su `src`. Los paquetes bajo `node_modules` no se leen. Lo que no se resuelve por ninguno de estos caminos es externo.
- Un barrel (`index.ts`) es un archivo como cualquier otro: quienes lo importan dependen de él, y él de lo que reexporta.
- `import type`, `export type … from`, y un import o reexport cuyos nombres están todos marcados `type` (`import { type A, type B }`) toman solo tipos: el compilador los borra, así que son `type` y no forman ciclos. Un nombre que es un valor, o un import por defecto junto a ellos, hace que el import cargue. `import()` es `deferred`: el módulo se carga cuando se ejecuta la llamada.
- Un especificador relativo que no resuelve a ningún archivo se reporta como no resuelto cuando nombra un script: sin extensión o con una de JavaScript o TypeScript. Una hoja de estilos o una imagen no es un archivo del grafo.
- No se ve: los alias de la configuración de un bundler (`resolve.alias` de Vite o webpack), los `imports` de `package.json` (`#internal`), los especificadores que se arman en tiempo de ejecución, ni los archivos `.vue` y `.svelte`.

Notas sobre C y C++:

- No se leen los directorios de include del build (`-I`, `include_directories` de CMake). Un `#include "a/b.h"` entre comillas se busca primero junto al archivo que lo incluye; después, con comillas o sin ellas, en cada directorio por encima y en el directorio `include` de cada uno; y por último dondequiera que un archivo del repositorio termine con esa ruta, cuando uno es el más cercano al que incluye.
- `#include <stdio.h>` y cualquier otro nombre suelto entre ángulos que no esté en esos directorios es un header del sistema: no agrega arista, aunque el repositorio tenga en otra parte un archivo con ese nombre.
- Un archivo que incluye un header usa también lo que define su archivo fuente: `foo.h` y el `foo.c` junto a él, o `include/x/foo.h` y `src/x/foo.c`. `km deps` muestra solo los includes que escribe el código, así que un archivo fuente y un header que incluyen la contraparte del otro no forman un ciclo; `km impact` sigue ambos, así que un cambio en `foo.c` alcanza a quien incluye `foo.h`.
- Las condiciones del preprocesador (`#ifdef`) no se evalúan: cuenta cada include.
- Un include entre comillas que no resuelve a ningún archivo del repositorio se reporta como no resuelto, salvo que nombre un header de la biblioteca de C o de POSIX (`"stdio.h"`, `"sys/types.h"`), al que un include entre comillas también puede llegar. Un include entre `<…>` nunca se reporta.

Notas sobre Java:

- Una clase se conoce por su paquete y su nombre, y vive en el archivo de su clase de nivel superior, dondequiera que esté la raíz de las fuentes (`src/main/java`, `src`, un módulo de un build de varios módulos).
- Un archivo usa las clases que nombra: las de su propio paquete y las de cada import a pedido (`import a.b.*`) por su nombre simple, cada clase que importa por sí sola y cualquier clase escrita con su paquete (`a.b.C`). Una clase anidada (`a.b.Outer.Inner`) y un import estático llevan al archivo de la clase exterior. Un import es un uso aunque nada nombre la clase.
- Cuando varios archivos declaran la misma clase (dos variantes de una biblioteca, una copia generada), se toma la más cercana al archivo que la nombra.
- El JDK y las bibliotecas no declaran ningún archivo del repositorio: sus clases son externas.
- Un campo, una variable o un método con el nombre de una clase no se distingue de ella.

Notas sobre C#:

- Un `using` nombra un namespace, no un archivo. Un tipo se conoce por su namespace (de bloque o de archivo) y su nombre, y un archivo usa los tipos que nombra.
- Un archivo ve por su nombre simple los tipos de cada namespace en que está y de los que lo rodean (`App.Web` ve `App`), del namespace global, de cada `using` y de cada `global using` escrito en su directorio o más arriba. Un alias (`using M = App.Models;`) nombra un tipo o un namespace, `using static` usa el tipo que nombra, y `[Audited]` nombra la clase `AuditedAttribute`.
- Un tipo parcial lo declara cada uno de sus archivos, y usarlo los usa a todos. Cuando dos proyectos declaran un tipo del mismo nombre, se toma el más cercano al archivo que lo nombra.
- Los tipos de .NET y de los paquetes de NuGet no declaran ningún archivo del repositorio: son externos. Los usings implícitos del SDK no traen nada del repositorio.
- Un método de extensión (`this` antes del primer parámetro, en una clase estática) se llama sobre un valor sin nombrar su clase. Una llamada después de un punto (`t.IsValueType()`) usa el archivo que declara un método de extensión con ese nombre, que recibe esa cantidad de argumentos, en un namespace que el archivo que llama ve. El tipo del receptor no se conoce: una llamada que varios archivos podrían atender es ambigua y no agrega arista, y un método de instancia con el mismo nombre y la misma aridad que una extensión visible se toma por ella. Los métodos de extensión privados quedan fuera.
- Un campo, una variable o un método con el nombre de un tipo no se distingue de él.

Notas sobre Ruby:

- `require_relative` se resuelve desde el archivo que lo escribe, igual que una ruta construida con `__dir__` o `__FILE__` (`File.expand_path('../x', __FILE__)`, `File.join(__dir__, 'x')`). `require`, `load` y `autoload` buscan la ruta bajo los directorios `lib`, `test` y `spec` del repositorio y las raíces de autoload de Rails (`app/*`, `app/*/concerns`), la más cercana primero; una ruta que no se encuentra en ninguna parte es una gema o la biblioteca estándar.
- La mayor parte del código de Rails no tiene `require`: un archivo usa los archivos que definen las constantes que nombra. Las constantes se buscan siempre, en cualquier proyecto, porque una constante cargada es global, sin importar qué la cargó (`require`, Zeitwerk, Bundler). Una referencia se busca completa desde los namespaces en que está escrita, del más interno al más externo (`Item` dentro de `module Shop` es `Shop::Item` antes que `Item`).
- Las clases y los módulos se anidan por indentación, como los tiene el código formateado. Un módulo que solo se abre para contener otras definiciones es un namespace, no una definición: `module Shop` alrededor de `class Cart` no hace que cada referencia a `Shop` use ese archivo. Una constante asignada en una clase o un módulo (`VERSION = "1"`, `Point = Struct.new(:x)`) es una definición.
- Una constante definida en varios archivos (una clase reabierta): la define el archivo que lleva su nombre como Zeitwerk nombra los archivos (`Shop::LineItem` en `shop/line_item.rb`). Si ninguno lo lleva, cuentan las definiciones más cercanas a la referencia, todas cuando están en un mismo directorio; repartidas en varios directorios sin una más cercana, la referencia es ambigua y queda fuera (`km impact` la cuenta). Una constante que ningún archivo define se busca por su ruta bajo las raíces de autoload.
- El código que se distribuye nunca usa lo que define un archivo de test o un directorio de tests; los tests ven ambos.
- Las clases del núcleo de Ruby (`String`, `Hash`, `Object`…) nunca son un uso, aunque un archivo del repositorio las reabra.
- Los comentarios, strings, heredocs, expresiones regulares y literales `%` no nombran nada; el código que interpola un string sí.
- No se ven: `const_get`, `send` y otra metaprogramación; los métodos que agrega una clase reabierta en un archivo que no lleva su nombre, cuando la referencia se resuelve al archivo que sí lo lleva; ERB y otras plantillas; rutas de autoload propias (`config.autoload_paths`) y directorios colapsados; los request specs que llegan a un controlador por su ruta.

Notas sobre Dart:

- Se leen las directivas al comienzo de un archivo: `import`, `export` y `part`, con cada URI de un import condicional (`if (dart.library.io) 'io.dart'`). `import … deferred as` es `deferred`.
- Una URI relativa se resuelve desde el archivo que importa, y `package:nombre/a.dart` a `lib/a.dart` del paquete cuyo `pubspec.yaml` declara ese nombre, el más cercano cuando son varios. Cualquier otro paquete y `dart:` son externos. Ejecuta `km deps` en un directorio que contenga el `pubspec.yaml`: desde `lib/` solo, ningún import `package:` se resuelve.
- Un archivo que exporta otros es un archivo como cualquier otro: quienes lo importan dependen de él, y él de lo que exporta. `show` y `hide` no acotan el import.
- Una biblioteca depende de sus partes. `part of` no agrega una arista de vuelta, porque ambas son una sola biblioteca: no forman un ciclo.
- Una URI del proyecto que no nombra ningún archivo se reporta sin resolver, a menudo una parte que `build_runner` todavía no ha generado (`user.g.dart`).

Notas sobre Kaikai:

- `import a.b.c` nombra `a/b/c.kai` relativo a la raíz de un paquete, no al archivo que importa. Se prueba cada directorio ancestro del archivo que importa, del más cercano al más lejano, así que ejecuta `km deps` en un directorio que contenga la raíz del paquete.
- Cuando ese archivo no existe, `import a` puede nombrar un directorio de paquete `a/` que tenga un `kai.toml`, donde el compilador busca: el import depende de `a/a.kai` o, cuando el paquete no tiene un archivo con su nombre, de cada archivo `.kai` que esté directamente dentro.
- Un import que no se resuelve a ningún archivo analizado es externo y no agrega ninguna arista.
- Varias sentencias en una línea van separadas por `;`, así que `import a; import b` lee ambos; lo que sigue a un `#` es comentario, e `import ?nombre` (un hueco de dependencia) no nombra ningún módulo.
- Cada archivo es un módulo propio. Los archivos de un paquete no comparten nombres: se importan entre sí como cualquier otro módulo (`import store`, `import notes.store`), así que sus únicas aristas son sus imports, y un cambio en uno alcanza a los archivos de su paquete que lo importan. A diferencia de Go, donde los archivos de un paquete se ven sin importarse y un import los alcanza a todos.

| Flag | Descripción |
|------|-------------|
| `--format {table,json,short,terse}` | Formato de salida (por defecto: table) |
| `--cycles-only` | Muestra solo los archivos que participan en un ciclo de dependencias |
| `--sort-by METRIC` | Ordena por `fan-out` (por defecto) o `fan-in` |
| `--top N` | Filas de la tabla (por defecto: 20); el JSON lista todos los archivos salvo que se indique `--top` |
| `--matrix` | Muestra la matriz de estructura de dependencias en vez de la tabla |
| `--depth N` | Niveles de directorios que la matriz muestra expandidos (por defecto: 1) |
| `--focus DIR` | Expande solo este directorio de la matriz y los que están sobre él |
| `--html FILE` | Escribe la matriz como una página HTML interactiva en este archivo |

Ejemplo de salida:

```
Dependency Graph
────────────────────────────────────────────────────────────────────────
 File                 Language Fan-In Fan-Out Cycle
────────────────────────────────────────────────────────────────────────
 report_helpers.rs        Rust     26       1    no
 util.rs                  Rust     25       2   yes
 walk.rs                  Rust     24       1    no
────────────────────────────────────────────────────────────────────────

Dependency cycles: 14
  Cycle 1 (3 files):
    cogcom/analyzer.rs
    cogcom/detection.rs
    cogcom/report.rs
```

Matriz de estructura de dependencias:

`--matrix` muestra qué archivo depende de cuál como una matriz de estructura de dependencias (DSM), como la dibuja IntelliJ IDEA. Filas y columnas son los mismos directorios y archivos, en el mismo orden; una columna lleva solo el número de su fila, para que la matriz siga siendo angosta. Una celda cuenta los archivos de su columna que usan archivos de su fila. Un directorio colapsado (`▸`) cuenta por todos los archivos bajo él; uno expandido (`▾`) encabeza las filas de lo que contiene. La raíz es el directorio más profundo que contiene todos los archivos, y un directorio que contiene solo otro se muestra junto con él (`lib/core/`).

Los hijos de cada directorio se ordenan de modo que un hermano va antes que los hermanos que usa: en un sistema en capas toda marca queda bajo la diagonal. Los hermanos que se usan entre sí forman un ciclo y quedan juntos, primero los que usan más del ciclo de lo que el ciclo los usa a ellos; el resto conserva el orden de sus nombres. Solo los usos que cargan o compilan ordenan las filas: los `type` y `deferred`, que no forman ciclos, se dibujan atenuados.

Una marca sobre la diagonal va contra las capas. La lista bajo la matriz da cada una con los usos detrás de ella, cinco como máximo, y por qué está ahí: en un ciclo entre archivos (`!` después del número, en rojo en una terminal), contra las capas cuando solo los directorios forman un ciclo (amarillo), o solo de tipos o diferido (atenuado). No hay colores cuando la salida no es una terminal o cuando `NO_COLOR` está definida.

`--depth N` expande los directorios que están a menos de N niveles bajo la raíz; `--focus DIR` expande solo ese directorio y los que están sobre él, con la ruta escrita como km la muestra. `--cycles-only` deja los archivos en ciclos. `--top` no se aplica a la matriz. Con `--format json` se entrega para herramientas y modelos: `rows` en su orden (`number`, `path`, un directorio termina en `/`, `level`), `groups` con los directorios expandidos, `cells` con `row`, `column`, `count`, `mark` (`cycle`, `layering`, `weak` o `plain`) y los `uses` detrás de cada una (`from`, `to`, `kind`, `cycle`), `above_diagonal` como pares `[row, column]`, e `inside` con los directorios colapsados cuyos archivos se usan entre sí (`row`, `path`, `uses`), primero los que tienen más. Cuando ninguna celda muestra un uso pero los archivos sí se usan entre sí, todos los usos quedan dentro de un directorio colapsado (un proyecto con todo su código bajo `src/`): el texto lo dice en lugar de la lista, con cada uno de esos directorios, sus usos y el `--focus` que lo abre. Una matriz más ancha que la terminal no se imprime: un `--depth` menor, `--focus` o `--html` resuelven eso.

`--html FILE` escribe la matriz como un único archivo HTML que no necesita nada más, en tema claro y oscuro. Abre como la mostraría el texto, y en él un directorio se expande y se colapsa con un clic en su triángulo (o todos a la vez), un clic en un nombre marca en dos colores lo que usa y lo que lo usa, y un clic en una celda lista los usos detrás de ella. Los encabezados quedan fijos al desplazar la matriz, cada celda se sombrea según su número y un nombre muestra su ruta completa al pasar el cursor. El ancho de la terminal no la limita.

```
$ km deps --matrix --focus shop/core
Dependency Structure Matrix
A cell counts the files of its column that use files of its row; ! marks a cycle.

                1  2  3  4  5
 1 main.py      ·
 2 ▸ billing/   1  ·
 3 ▸ web/       1  1  ·
   ▾ core/
 4   db.py            1  · 1!
 5   models.py     1  2 1!  ·

Above the diagonal: 1 cell
  shop/core/models.py → shop/core/db.py: 1, in a cycle
    shop/core/models.py → shop/core/db.py
```

### `km authors` -- Resumen de propiedad por autor

Resume la propiedad del código de todo el proyecto por autor. Agrupa los datos de `git blame` para responder "¿quién sabe qué?" a nivel de equipo: complementa a `km knowledge` (vista por archivo) con una vista del equipo. El blame se lee igual que en `km knowledge` (ver [Quién escribió cada línea](#quién-escribió-cada-línea)). "Last Active" es la fecha del último commit del autor, toque lo que toque.

```bash
km authors [path]
```

Opciones:

| Flag | Descripción |
|------|-------------|
| `--since DURATION` | Cuenta solo las líneas commiteadas desde este momento, por fecha de commit como la leen los demás comandos (p. ej. `6m`, `1y`, `30d`) |
| `--no-copies` | No sigue las líneas copiadas entre archivos: más rápido, y quien movió las líneas cuenta como su autor |
| `--format {table,json,short,terse}` | Formato de salida (por defecto: table) |

El dueño principal de cada archivo se elige como en `km knowledge`. Los autores con tantas líneas como otro se listan por identidad.

Ejemplo de salida:

```
──────────────────────────────────────────────────────────────────────
 Author              Owned      Lines  Languages    Last Active
──────────────────────────────────────────────────────────────────────
 E. Diaz                38       8432  Rust, TOML   2026-03-15
 R. Ramirez              4        312  Rust         2026-02-10
──────────────────────────────────────────────────────────────────────
```

### `km age` -- Análisis de antigüedad de archivos

Clasifica los archivos fuente como **Active**, **Stale** o **Frozen** según cuánto tiempo hace que se modificaron por última vez en el historial de git. Ayuda a identificar código descuidado o abandonado.

```bash
km age [path]
```

#### Clasificación por estado

| Estado | Condición | Significado |
|--------|-----------|---------|
| ACTIVE | Modificado dentro de los últimos `--active-days` días (por defecto: 90) | Se toca con regularidad |
| STALE | Entre `--active-days` y `--frozen-days` (por defecto: 365) | Descuidado |
| FROZEN | Sin modificaciones hace más de `--frozen-days` días | Posiblemente abandonado |

Opciones:

| Flag | Descripción |
|------|-------------|
| `--active-days N` | Umbral en días para el estado Active (por defecto: 90) |
| `--frozen-days N` | Umbral en días para el estado Frozen (por defecto: 365) |
| `--sort-by METRIC` | Ordena por `date` (los más antiguos primero, por defecto), `status` o `file` |
| `--status FILTER` | Muestra solo los archivos con este estado: `active`, `stale` o `frozen` |
| `--format {table,json,short,terse}` | Formato de salida (por defecto: table) |

Ejemplo de salida:

```
──────────────────────────────────────────────────────────────────────────────
 File                    Language     Last Modified  Days  Status
──────────────────────────────────────────────────────────────────────────────
 src/legacy/parser.rs    Rust           2023-01-15   840  FROZEN
 src/util.rs             Rust           2024-09-20   197  STALE
 src/main.rs             Rust           2026-03-01    34  ACTIVE
──────────────────────────────────────────────────────────────────────────────

  ACTIVE     12  (modified < 90 days)
  STALE       8  (90 days – 365 days)
  FROZEN      3  (not modified > 365 days)
```

### `km score` -- Puntaje de salud del código

Calcula un puntaje general de salud del código para el proyecto, con una nota que va de A++ (excepcional) a F-- (problemas graves). Usa solo métricas estáticas (no requiere git).

Hay tres modelos de puntaje: `cogcom`, el modelo por defecto, basado en la complejidad cognitiva (5 dimensiones); `cogcom-0.35`, las mismas dimensiones con los pesos que tenían hasta la v0.35; y `legacy`, basado en el índice de mantenibilidad y la complejidad ciclomática (6 dimensiones).

Los archivos que no son código (Markdown, TOML, JSON, etc.) se excluyen automáticamente. Los bloques de test en línea (`#[cfg(test)]`) se excluyen de todas las dimensiones, ver [Tests en línea](#tests-en-línea).

Un objetivo sin nada que calificar, sin archivos de código (un README, un archivo de configuración, un archivo fuente vacío), no recibe nota en vez de F--: el informe dice que no hay nada que calificar y muestra `-` en el puntaje, la nota y cada dimensión, `--format json` da `null` en `score` y `grade` y mantiene todas las claves, `--format terse` imprime `-`, y el badge es gris y dice `not graded`. Si hay archivos de código pero ninguno se puede leer, es un error, no un objetivo sin nada que calificar.

Una dimensión que ningún archivo del objetivo puede medir tampoco tiene puntaje: por ejemplo Halstead Effort, en un archivo sin nada que contar para Halstead (un archivo Ruby de líneas `require`, un archivo JavaScript de imports de efecto secundario, un archivo Go que solo tiene su cláusula `package`, un archivo TypeScript solo de tipos) o en un lenguaje sin reglas de Halstead (los que [`km hal`](#km-hal----métricas-de-complejidad-de-halstead) no lista), y con ella el Maintainability Index de los modelos legacy y experimental. La tabla muestra `-` en ella y dice por qué debajo (`Halstead Effort not measured; its weight is spread over the other dimensions.`), `--format json` da `null`, y el puntaje del proyecto es la media ponderada de las dimensiones que se midieron. El puntaje propio de un archivo, en "Files Needing Attention", `km map` y `--gate-scope changed`, deja fuera de la misma forma las métricas que le faltan. Hasta v0.48 una dimensión así contaba 0.0 en el puntaje del proyecto y 50 en el de un archivo: `km score` sobre un archivo solo de líneas `require` daba B- (79.0), y el archivo mismo 86.7 en "Files Needing Attention".

Con `--trend`, un gate sin nada que comparar pasa, y lo dice en stderr (`note: nothing to grade in README.md (no code files measured); --fail-below skipped`): `--fail-below` cuando no hay nada que calificar ahora, `--fail-if-worse` cuando no hay nada que calificar ahora o en la ref. Con `--gate-scope changed`, las líneas duplicadas se comparan igual cuando la ref no tenía código, porque se cuentan, no se califican. Así un gate que revisa cada ruta modificada no falla por la documentación, y eliminar todo el código bajo una ruta no hace fallar `--fail-if-worse`. La ref se lee con las mismas reglas que el árbol de trabajo: [submódulos](#submódulos) y [`.gitignore`](#gitignore).

```bash
km score [path]
km score --model cogcom-0.35 [path]  # los pesos hasta la v0.35
km score --model legacy [path]    # modelo de MI + ciclomática
```

#### Dimensiones y pesos (por defecto: cogcom)

| Dimensión | Peso | Qué mide |
|-----------|--------|-----------------|
| Complejidad cognitiva | 32% | Método de SonarSource, penaliza el anidamiento |
| Duplicación | 21% | % de código duplicado en todo el proyecto |
| Complejidad por indentación | 16% | Desviación estándar de la profundidad de indentación |
| Esfuerzo de Halstead | 21% | Esfuerzo mental por LOC |
| Tamaño de archivo | 10% | Puntaje completo hasta 500 LOC; baja a 0 en 4.000 |

Hasta la v0.35 el tamaño de archivo pesaba 15%, y las demás dimensiones 30%, 20%, 15% y 20%. Ahora pesa menos porque el tamaño ya influye en las otras dimensiones: un archivo grande tiene más código que puede ser complejo, y el puntaje del proyecto es un promedio ponderado por líneas de código. Los estudios sobre módulos encuentran que los defectos crecen menos que proporcionalmente con el tamaño, así que partir un archivo no lo hace por sí solo menos propenso a fallas; lo que el tamaño mide bien es el costo de leerlo y cambiarlo. Los cinco puntos pasaron a las demás dimensiones en proporción a sus pesos. `--model cogcom-0.35` calcula con los pesos anteriores, para comparar con resultados previos o para mantener una compuerta de CI donde estaba.

#### Modelo experimental (--experimental)

`km score --experimental` calcula con el Maintainability Index (variante de Visual Studio, 0–100) en lugar del esfuerzo de Halstead, con su mismo peso (21%), y muestra al lado el puntaje del modelo por defecto, a partir de la misma medición. El MI pondera juntos el volumen de Halstead, la complejidad ciclomática y el tamaño; un archivo obtiene 0 con MI 0, 40 con 5, 60 con 10, 80 con 20 (donde Visual Studio pasa a verde), 90 con 30, 97 con 45 y 100 desde 60. A diferencia de las demás dimensiones, el MI del proyecto es el promedio simple de sus archivos, sin ponderar por líneas: el MI ya baja con el tamaño de un archivo, y ponderarlo contaría el tamaño dos veces. Sirve para probar la dimensión, no para compuertas: no se puede combinar con `--model` ni con `--trend`.

En los proyectos donde se probó, el puntaje experimental queda a unos 1,5 puntos del normal, en el mismo orden: el MI sigue de cerca a Halstead, del que en buena parte se calcula. Un proyecto cuyo peor código está en unos pocos archivos grandes entre muchos chicos obtiene más que con el modelo por defecto (jq: F 51,3 contra D 60,5), porque cada archivo cuenta una vez.

```
 Experimental: Maintainability Index (Visual Studio) in place of Halstead Effort.
 Default model: B+ (83.2)  →  experimental: B (81.8), -1.5
```

`--format json` agrega un objeto `baseline` con el puntaje y la nota del modelo por defecto; `--format short` agrega una línea `baseline`.

#### Dimensiones y pesos (--model legacy)

| Dimensión | Peso | Qué mide |
|-----------|--------|-----------------|
| Índice de mantenibilidad | 30% | MI de verifysoft, normalizado a 0-100 |
| Complejidad ciclomática | 20% | Complejidad máxima por archivo |
| Duplicación | 15% | % de código duplicado en todo el proyecto |
| Complejidad por indentación | 15% | Desviación estándar de la profundidad de indentación |
| Esfuerzo de Halstead | 15% | Esfuerzo mental por LOC |
| Tamaño de archivo | 5% | Puntaje completo hasta 500 LOC; baja a 0 en 4.000 |

Cada dimensión se agrega como un promedio ponderado por LOC sobre todos los archivos (salvo la duplicación, que es un único valor a nivel de proyecto). El puntaje del proyecto es el promedio ponderado de los puntajes de las dimensiones: su suma ponderada cuando se midieron todas.

#### Escala de notas

| Nota | Rango de puntaje | Nota | Rango de puntaje |
|-------|------------|-------|------------|
| A++ | 97-100 | C+ | 73-76 |
| A+ | 93-96 | C | 70-72 |
| A | 90-92 | C- | 67-69 |
| A- | 87-89 | D+ | 63-66 |
| B+ | 83-86 | D | 60-62 |
| B | 80-82 | D- | 57-59 |
| B- | 77-79 | F | 50-56 |
| | | F- | 40-49 |
| | | F-- | 0-39 |

Opciones:

| Flag | Descripción |
|------|-------------|
| `--model MODEL` | Modelo de puntaje: `cogcom` (por defecto), `cogcom-0.35` (los pesos hasta la v0.35) o `legacy` (MI + ciclomática) |
| `--experimental` | Calcula con el Maintainability Index en lugar del esfuerzo de Halstead, comparado con el modelo por defecto |
| `--trend [REF]` | Compara el puntaje actual con una ref de git (por defecto: `HEAD`). Muestra el cambio: `B- → B (+2.3)`. Útil para revisar un PR: `--trend origin/main` |
| `--fail-if-worse` | Con `--trend`: termina con código 1 si el puntaje bajó más que `--gate-tolerance`. Pasa, con una nota, cuando no hay nada que calificar ahora o en la ref (con `--gate-scope changed`, las líneas duplicadas se comparan igual cuando solo la ref no tiene nada que calificar) |
| `--gate-tolerance POINTS` | Caída de puntaje que `--fail-if-worse` permite antes de fallar (por defecto: `0.01` con `--gate-scope project`, `0.5` con `--gate-scope changed`). Compara los puntajes sin redondear |
| `--gate-scope {project,changed}` | Qué compara `--fail-if-worse` (por defecto: `project`, el puntaje agregado). `changed` mira solo los archivos que toca el diff: falla si un archivo modificado o renombrado termina por debajo del puntaje que el proyecto tenía en la ref después de bajar más que `--gate-tolerance`, o si crecen las líneas duplicadas del proyecto. Los archivos por encima del puntaje del proyecto, los archivos nuevos y los eliminados nunca la hacen fallar, así que quitar código sano no puede empeorar el veredicto. El informe lista cada archivo modificado con su puntaje de antes y de después |
| `--fail-below GRADE` | Con `--trend`: termina con código 1 si la nota está por debajo de `GRADE` (p. ej. `B-`). Pasa, con una nota, cuando no hay nada que calificar. Se puede sobrescribir en `.kimun.toml` |
| `--badge ARCHIVO` | Escribe un badge del puntaje: un SVG, o el JSON de un badge endpoint de shields.io cuando `ARCHIVO` termina en `.json` (mira [Badge](#badge)) |
| `--format {table,json,short,terse}` | Formato de salida (por defecto: table) |
| `--include-tests` | Incluye los tests, ejemplos y benchmarks en el análisis (excluidos por defecto) |
| `--bottom N` | Cantidad de peores archivos que se muestran en "needs attention" (por defecto: 10) |
| `--min-lines N` | Mínimo de líneas para un bloque duplicado (por defecto: 6). Con cero se desactiva la detección de duplicados. |
| `--include-imports` | Cuenta las [declaraciones de import](#declaraciones-de-import) como código duplicado (se omiten por defecto) |

Ejemplo de salida:

```
Code Health Score
──────────────────────────────────────────────────────────────────
 Project Score:  A (91.2)
 Files Analyzed: 142
 Total LOC:      19,084
──────────────────────────────────────────────────────────────────
 Dimension                 Weight   Score   Grade
──────────────────────────────────────────────────────────────────
 Cognitive Complexity         32%    84.1   B+
 Duplication                  21%   100.0   A++
 Indentation Complexity       16%    93.2   A+
 Halstead Effort              21%    87.5   A-
 File Size                    10%   100.0   A++
──────────────────────────────────────────────────────────────────

 Files Needing Attention (worst per-file scores, excl. duplication)
──────────────────────────────────────────────────────────────────
 Score  Grade  File                       Issues
──────────────────────────────────────────────────────────────────
  57.7  D-     ./src/deps/analyzer.rs     Cognitive: 36
  61.0  D      ./src/cogcom/analyzer.rs   Cognitive: 35
  70.3  C      ./src/smells/rules.rs      Cognitive: 20
  71.6  C      ./src/hal/tokenizer.rs     Cognitive: 22
  71.8  C      ./src/loc/mod.rs           Cognitive: 19
  72.8  C      ./src/knowledge/mod.rs     Cognitive: 21
  73.8  C+     ./src/dups/mod.rs          Cognitive: 19
  75.0  C+     ./src/cli_help.rs          Cognitive: 17
  75.6  C+     ./src/test_blocks.rs       Cognitive: 17
  77.3  B-     ./src/walk.rs              Cognitive: 16
──────────────────────────────────────────────────────────────────
```

#### Badge

`--badge ARCHIVO` escribe un badge del puntaje para un README, además del informe: un SVG autocontenido con el estilo plano de shields.io, coloreado según la letra de la nota (A verde, B verde claro, C amarillo, D naranja, F rojo; gris, `not graded`, cuando no hay nada que calificar), o, cuando `ARCHIVO` termina en `.json`, el JSON de un [badge endpoint de shields.io](https://shields.io/badges/endpoint-badge).

```bash
km score --badge .github/km-score.svg
```

```markdown
[![km score](.github/km-score.svg)](https://kimun.tools)
```

Un badge guardado en el repositorio está tan al día como su última ejecución, y un workflow no puede hacer commit en una rama protegida. Para mantenerlo vigente, [kimun-action](https://github.com/lnds/kimun-action) lo hace en GitHub Actions: instala `km`, escribe las dos formas del badge y, con `actions/deploy-pages`, las publica en GitHub Pages en cada push. El README apunta entonces a `https://OWNER.github.io/REPO/km-score.svg`, o a `https://img.shields.io/endpoint?url=https://OWNER.github.io/REPO/km-score.json`. Su README tiene el workflow completo.

#### `km score diff` -- Comparar el puntaje con una ref de git

Extrae el árbol de archivos en la ref indicada, calcula el puntaje de ambas instantáneas y muestra una tabla de diferencias por dimensión. Ambas se leen con las mismas reglas: [submódulos](#submódulos) y [`.gitignore`](#gitignore). Útil para revisar cómo afectan los commits a la calidad del código.

```bash
km score diff                          # compara con HEAD (cambios sin commit)
km score diff --git-ref HEAD~1         # compara con el commit anterior
km score diff --git-ref main           # compara con la rama main
km score diff --format json            # salida legible por máquinas
```

Opciones:

| Flag | Descripción |
|------|-------------|
| `--git-ref REF` | Ref de git con la que se compara (por defecto: `HEAD`) |
| `--model MODEL` | Modelo de puntaje: `cogcom` (por defecto), `cogcom-0.35` o `legacy` |
| `--format {table,json,short,terse}` | Formato de salida (por defecto: table) |
| `--bottom N` | Cantidad de peores archivos que se muestran (por defecto: 10) |
| `--min-lines N` | Mínimo de líneas para un bloque duplicado (por defecto: 6). Con cero se desactiva la detección de duplicados. |
| `--include-imports` | Cuenta las [declaraciones de import](#declaraciones-de-import) como código duplicado (se omiten por defecto) |

### `km map` -- Diagrama de círculos del código

Dibuja el código como círculos anidados, el diagrama de *Your Code as a Crime Scene*: cada directorio es un círculo que contiene los círculos de sus subdirectorios y archivos, el área de un archivo crece con sus líneas de código, y una métrica colorea los archivos. Una tabla ordena archivos; el mapa muestra dónde están los que resaltan, si dispersos o reunidos en un módulo, y cuán grande es ese módulo junto al resto.

```bash
km map --html map.html [path]
km map --html map.html --color-by hotspots --since 6m
km map --format json [path]   # el árbol dispuesto, para otras herramientas
```

La página es un único archivo HTML que no necesita nada más, en tema claro y oscuro. Un clic en un directorio hace zoom en él, un clic fuera de él o en **Up** lo deshace; al pasar el cursor sobre un archivo se ven su ruta, sus líneas y su valor. Los nombres de los directorios aparecen cuando su círculo es suficientemente grande. Al pie, la página da crédito a aquello en que se basa.

Los dos extremos de la escala son naranja bermellón y azul (Okabe-Ito), que se distinguen con todo tipo de daltonismo. **Patterns** los dibuja además sin color, líneas sobre los archivos naranjas y puntos sobre los azules, para imprimir en blanco y negro; la página se imprime con sus colores y sin sus controles.

| `--color-by` | Colores | Como |
|---|---|---|
| `score` (por defecto) | naranja bajo 70, gris de 70 a 90, azul desde 90 | `km score`, por archivo |
| `hotspots` | naranja según la proporción del hotspot mayor, gris bajo una décima de él | `km hotspots` |
| `churn` | alto naranja, medio naranja pálido, bajo gris | `km churn` |
| `age` | activo azul, inactivo gris, congelado naranja pálido | `km age` |
| `knowledge` | crítico naranja a bajo gris; naranja cuando el dueño está inactivo | `km knowledge` |
| `cycles` | naranja cuando el archivo está en un ciclo de dependencias | `km deps` |
| `llm` | azul desde 95 (apto para LLM), gris desde 70 (requiere cuidado), naranja bajo 70 (riesgo para LLM) | preparación para agentes de código, según `km score` |

Sobre el mapa va la proporción de las líneas en cada lado de la escala (`85% an LLM risk · 9% needing care · 5% LLM-friendly`), y en él una etiqueta con la ruta del directorio donde más se reúne cada lado (`Most LLM risk: src/tui/`), no el único lugar de ese lado: el directorio bajo la raíz con más de esas líneas y la mayor proporción de ellas, un directorio que es una parte del código y no casi todo. `--color-by llm` sigue la afirmación de que los agentes de código trabajan bien solo sobre código sano: CodeScene pone la vara en 9,5 de su Code Health, y 95 es su equivalente en la escala de 0 a 100 de `km score`, que se mide de otra forma. Ambos umbrales se pueden cambiar en `.kimun.toml` (`[map] llm_friendly = 95`, `llm_risk = 70`).

Los archivos sin valor (sin historia, un lenguaje sin grafo de dependencias) se dibujan tenues. Las métricas de git necesitan un repositorio y leen la historia desde `--since`; los umbrales vienen de `.kimun.toml` como los leen sus comandos. El layout empaqueta los hijos de cada directorio del más grande al más chico, luego por nombre, como `d3.pack` empaqueta círculos, así que el mismo código da el mismo mapa.

| Flag | Descripción |
|------|-------------|
| `--html FILE` | Escribe el mapa como una página HTML interactiva en este archivo |
| `--color-by METRIC` | `score` (por defecto), `hotspots`, `churn`, `age`, `knowledge`, `cycles` o `llm` |
| `--since TIME` | Lee la historia desde este momento (p. ej. `6m`, `1y`, `30d`) |
| `--format {table,json}` | `json` imprime el árbol dispuesto: cada nodo con `x`, `y`, `r`, `depth`, `parent`, `lines`, y para los archivos `heat` (-1 a 1) y `label` |

### `km docs refs` -- Referencias muertas en la documentación

La documentación se refiere al código: archivos, directorios, encabezados de otros documentos. Cuando el código avanza, esas referencias mueren sin que nadie lo note, y un archivo de instrucciones para agentes de código que nombra un archivo que ya no está manda al agente por el camino equivocado. `km docs refs` lee los documentos Markdown del repositorio y lista las referencias que no llevan a ninguna parte.

```bash
km docs refs [ruta]
km docs refs --since-ref origin/main --fail-on-dead   # en CI
km docs refs --format github                          # anotaciones en el pull request
```

| Qué | Muerta cuando |
|-----|---------------|
| Links e imágenes: `[texto](ruta)`, `![alt](ruta)`, `[etiqueta]: ruta`, `<a href>`, `<img src>` | el archivo no existe, desde el documento, o desde la raíz del repositorio para una ruta que empieza con `/` |
| Anclas: `ruta.md#encabezado`, `#encabezado` | el documento Markdown no tiene ese encabezado, nombrado como lo nombra GitHub (`## Instalación` es `#instalación`), ni un elemento con ese `id` o `name` |
| Rutas en code spans: `` `src/kind.rs` ``, `` `scripts/` ``, `` `src/kind.rs:42` `` | el repositorio tuvo esa ruta alguna vez y ya no la tiene |

Una ruta en un code span está viva cuando existe desde el documento o desde la raíz, o cuando es el final de una ruta del repositorio (`` `deps/graph.rs` `` nombra `src/deps/graph.rs`). Cuenta como muerta solo si la historia del repositorio la tuvo alguna vez, así que la estructura de un ejemplo (`` `src/lib.rs` `` en una guía sobre paquetes de Rust) o un archivo que un plan aún no crea no se toman por una. Fuera de un repositorio git, una ruta se lee cuando su primer nombre es el de un archivo o directorio del árbol. Las URLs nunca se descargan; un link absoluto sin extensión (`/docs/score/`) es una ruta de un sitio construido con los documentos, no un archivo. El código en bloques (con cercas o indentado), el front matter y los comentarios HTML no se refieren a nada.

Con `--since-ref`, los documentos cambiados desde la ref conservan todas sus referencias muertas, y los demás solo las que nombran un archivo que el cambio tocó: un pull request que borra o mueve un archivo sabe qué documentos aún lo nombran.

| Flag | Descripción |
|------|-------------|
| `--since-ref REF` | Solo los documentos cambiados desde REF, y las referencias a archivos cambiados desde ella |
| `--fail-on-dead` | Termina con código 1 si encuentra una referencia muerta |
| `--include-tests` | Lee también los documentos bajo directorios de tests (se omiten por defecto, como fixtures) |
| `--format {table,json,short,terse,github,codeclimate}` | Formato de salida (por defecto: table). `terse` imprime el número de referencias muertas |

Ejemplo de salida:

```
────────────────────────────────────────────────────────────────────
 Document            Line Reference               Problem
────────────────────────────────────────────────────────────────────
 docs/guide.md         42 src/parser/old.rs       no such path
 docs/guide.md         57 ../README.md#install    no such heading
 tools/README.md        9 baselines/run.sh        no such file
────────────────────────────────────────────────────────────────────
 3 dead of 512 references, in 2 of 38 documents
```

El JSON lista `documents`, `references` y cada referencia muerta con su `document`, `line`, `reference`, `form` (`link`, `image` o `code`) y `missing` (`file`, `heading` o `path`). `km ai` ofrece el comando a un LLM como la herramienta `km_docs_refs`.

### `km docs links` -- El grafo de notas

Una base de conocimiento, un sitio de documentación o un segundo cerebro es un grafo de notas, y su salud es una propiedad de ese grafo: notas a las que nada enlaza, links que no llevan a ninguna parte, unas pocas notas de las que todo depende, grupos de notas aislados del resto. `km docs links` lee los links entre documentos Markdown y los reporta.

```bash
km docs links [ruta]
km docs links kb/ --top 50
km deps --kind docs --matrix   # el mismo grafo con las herramientas de dependencias
```

| Link | Lleva a |
|------|---------|
| `[texto](ruta.md)` | el documento en esa ruta, desde el que enlaza (desde el directorio recorrido para una ruta que empieza con `/`) |
| `[[Nota]]`, `[[kb/Nota\|texto]]`, `![[Nota]]` | un wikilink, como lo resuelven Obsidian, Foam y Logseq: por ruta desde la raíz, si no por nombre de nota, sin mayúsculas ni extensión; de varias notas con ese nombre, la más cercana |

Las URLs y las anclas solas no enlazan a ninguna nota, y un link a un archivo que no es documento no es una arista. Un link absoluto sin extensión es una ruta de un sitio.

| Se reporta | Qué |
|------------|-----|
| Links rotos | ningún archivo tiene la ruta, ninguna nota el nombre |
| Huérfanas | notas a las que no enlaza ninguna nota, salvo los puntos de entrada: README, index, SUMMARY, CLAUDE, AGENTS, CHANGELOG, CONTRIBUTING y similares |
| Hubs | las notas más enlazadas |
| Islas | grupos de notas enlazadas entre sí y con ningún otro grupo, salvo el mayor |

Con `--kind docs`, `km deps` construye el mismo grafo: fan-in y fan-out de cada nota, ciclos, `--matrix` y su página HTML, y los links rotos como imports sin resolver. Sin `--kind`, los documentos quedan fuera del grafo de dependencias como antes.

| Flag | Descripción |
|------|-------------|
| `--top N` | Filas de cada tabla (por defecto: 20); el JSON lista todas las entradas salvo que se indique |
| `--format {table,json,short,terse}` | Formato de salida (por defecto: table). `terse` imprime el número de links rotos |

### `km docs context` -- Archivos que dirigen a los agentes de código

`CLAUDE.md`, `AGENTS.md`, las reglas de Cursor y Copilot, las skills y las definiciones de agentes y comandos se cargan en el contexto del modelo. Crecen, se repiten entre sí y sus reglas se acumulan, mientras los modelos usan peor los contextos largos, y peor aún lo que queda al medio (Liu et al., *Lost in the Middle*, TACL 2024). `km docs context` los mide. No llama a ningún modelo.

```bash
km docs context [ruta]
km docs context --max-tokens 8000   # en CI
km docs context lib/pkg --fail-on-truncated
```

| Rol | Archivos |
|-----|----------|
| `instructions` | los archivos de cada [agente](#qué-lee-cada-agente), leídos en cada tarea bajo su directorio |
| `rules` | `.cursorrules`, `.cursor/rules/`, `.windsurfrules`, `.github/copilot-instructions.md`, `.github/instructions/` |
| `skill`, `agent`, `command` | `.claude/skills/` (y cualquier `SKILL.md`), `.claude/agents/`, `.claude/commands/` |

| Medida | Qué |
|--------|-----|
| Tokens | aproximados: caracteres / 4 |
| Cargas | estimaciones por agente en el recorrido desde la raíz del repositorio hasta cada directorio con instrucciones, y hasta el directorio analizado |
| Reglas | líneas de prosa que piden algo (`must`, `never`, `always`, `do not`, `should`, `debe`, `nunca`, `siempre`, …): una medida gruesa de cuánto se pide |
| Repetidas | líneas de prosa presentes en más de un archivo de contexto; un enlace como `AGENTS.md → CLAUDE.md` no repite nada |
| Muertas | las referencias que [`km docs refs`](#km-docs-refs----referencias-muertas-en-la-documentación) encuentra muertas |
| Commits, Cambio | cuántas veces cambió cada archivo y cuándo fue la última, en un repositorio git |

En las cargas de Claude, una referencia relativa como `@AGENTS.md` o `@package.json` en la
prosa suma los tokens estimados del archivo. Un puente de 11 caracteres y una guía de 401
cuestan unos 3 + 101 = 104 tokens. Usa `km docs context --format json` para consultar el
esquema versión 1. Cada carga conserva `tokens` y `files` directos y agrega
`imported_tokens`, `imported_files`, `effective_tokens` (la suma) e `import_warnings` con
origen, línea, importación y motivo. Cada ruta relativa al repositorio cuenta una vez por carga, de
forma independiente para cada directorio y agente.

Las importaciones se resuelven desde cada archivo de origen dentro del repositorio hasta
cuatro saltos. Califican los archivos regulares en UTF-8 aceptados por el recorrido
filtrado (incluidos archivos no Markdown como `@package.json`); las menciones `@` anidadas
solo se siguen dentro de archivos Markdown. Cada archivo adicional tiene un límite de
1 MiB (`too-large`); los archivos binarios o que no son UTF-8 se informan como `unreadable`.
Escapa los espacios con barra inversa. Se ignoran ejemplos de código, rutas entre
comillas y menciones de prosa como `@types/node` o `@pytest.fixture`. Se informan ciclos,
salidas del repositorio, profundidad excesiva e importaciones sin resolver. Al analizar un
subdirectorio, los patrones `--exclude` se evalúan respecto a ese directorio dentro de él y
respecto a la raíz del repositorio para archivos importados fuera de él; excluir un archivo
importado hace fallar `--with-imports` como no medido. Los enlaces
directos cuyo destino sigue dentro del repositorio continúan midiéndose; solo los enlaces
que salen del repositorio o archivos directos ilegibles aparecen en `unmeasured`. Si falta
una instrucción directa, `--max-tokens` falla. Con `--with-imports`, `--max-tokens`
comprueba `effective_tokens` y también falla si una importación existente dentro del
repositorio no pudo medirse. El formato corto cuenta `unmeasured`, `import_warnings`
(sumadas por carga) y `max_effective`. `max_load` y el formato terse mantienen la carga
directa. La estimación excluye preferencias, reglas condicionales, configuración personal y
contexto dinámico. Los demás agentes muestran solo costes directos.

#### Qué lee cada agente

| Agente | Archivos | En un directorio | Bytes |
|--------|----------|------------------|-------|
| `agents` | `AGENTS.override.md`, `AGENTS.md` | el primero presente | 32768 |
| `claude` | `CLAUDE.md`, `.claude/CLAUDE.md`, `CLAUDE.local.md` | todos | sin límite |
| `gemini` | `GEMINI.md` | todos | sin límite |

`agents` representa a las herramientas que leen `AGENTS.md`, con la precedencia y el presupuesto de Codex. `.kimun.toml`, en la raíz del repositorio, cambia un agente o agrega otro:

```toml
[docs.agents.agents]
max_bytes = 65536                 # las demás claves conservan su valor por defecto

[docs.agents.aider]
files = ["CONVENTIONS.md"]        # nombres, o rutas bajo cada directorio

[docs.agents.gemini]
files = []                        # desactivado
```

`select` es `"first"`, el primero de `files` presente en cada directorio, o `"all"`, el valor por defecto de un agente nuevo. `max_bytes` lo comparten los archivos de una carga desde la raíz del repositorio hacia abajo. Un archivo en blanco no gasta nada. Un archivo que el recorrido deja fuera, como uno ignorado por git, no está presente y no gana a ninguno.

Una carga empieza en la raíz del repositorio, también cuando se analiza un subdirectorio: con un `AGENTS.override.md` de 17 bytes y un `AGENTS.md` de 5 en la raíz, un `lib/AGENTS.md` de 7 y `max_bytes = 20`, `km docs context lib/pkg` muestra una carga de 7 tokens de los que se cargan 6, y por qué:

```json
"left_out": [
  { "file": "AGENTS.md", "reason": "shadowed", "bytes": 5, "loaded_bytes": 0 },
  { "file": "lib/AGENTS.md", "reason": "truncated", "bytes": 7, "loaded_bytes": 3 }
]
```

El motivo es `shadowed` (ganó otro nombre del directorio), `truncated` (solo cabe su comienzo) u `over-budget` (no quedaba nada para él). `tokens` cuenta enteros los archivos que ganaron y es lo que comprueba `--max-tokens`; `loaded_tokens` cuenta lo que cabe. El presupuesto no cuenta las importaciones. `--fail-on-truncated` falla con los dos últimos motivos.

`--max-tokens N` termina con código 1 cuando una carga pasa de N tokens. Los archivos ignorados por git no se leen, y `.claude/` suele estarlo; `--kind` no aplica, los flags de exclusión sí.

| Flag | Descripción |
|------|-------------|
| `--max-tokens N` | Termina con código 1 cuando una carga directa pasa de N tokens |
| `--with-imports` | Cuenta las importaciones locales de Claude en `--max-tokens` (requiere `--max-tokens`) |
| `--fail-on-truncated` | Termina con código 1 cuando el `max_bytes` de un agente corta un archivo de una carga o lo deja fuera |
| `--top N` | Filas de cada tabla (por defecto: 20); el JSON lista todas las entradas |
| `--format {table,json,short,terse}` | Formato de salida (por defecto: table). `terse` imprime los tokens de la carga mayor |

### `km docs stale` -- Documentos atrasados respecto del código

La auditoría de una base de conocimiento a lo largo del tiempo: los documentos cuyo código cambió después que ellos. Donde [`km impact`](#documentación-que-quedó-atrás) vigila un cambio antes de mergearlo, `km docs stale` mira el repositorio entero tal como está.

```bash
km docs stale [ruta]
km docs stale kb/ --top 50
```

Un documento describe un archivo como lo lee `km impact`: lo cubre (`covers:` en su front matter, o `[docs] covers` en `.kimun.toml`) o lo nombra (un link, una ruta en un code span, entera o por su final, o un directorio de dos nombres o más sobre él). Los documentos nunca son descritos, y se omiten los changelogs y los globs de `[docs] ignore`. Un documento está atrasado cuando un archivo que describe cambió después del último cambio del documento, en la historia commiteada.

```
───────────────────────────────────────────────────────────────────────────────
 Document                 Updated     Behind  Commits  Describes
───────────────────────────────────────────────────────────────────────────────
 kb/payments/refunds.md   2026-01-10    143d       12  apps/payments/lib/refund.ex (+3)
 docs/architecture.md     2026-04-02     51d        3  lib/billing/invoice.ex
───────────────────────────────────────────────────────────────────────────────
 2 of 38 documents are behind the code they describe
```

`Behind` es el tiempo entre el último cambio del documento y el último cambio de lo que describe, de mayor a menor; `Commits`, los commits distintos a esos archivos desde que cambió el documento. El JSON lista cada documento atrasado, con `updated`, `days_behind`, `commits` y cada archivo con `changed` y `commits`.

| Flag | Descripción |
|------|-------------|
| `--top N` | Filas de la tabla (por defecto: 20); el JSON lista todos los documentos salvo que se indique |
| `--format {table,json,short,terse}` | Formato de salida (por defecto: table). `terse` imprime el número de documentos atrasados |

### `km infra smells` -- Olores de seguridad del código de infraestructura

El código de infraestructura tiene sus propios defectos, y los de seguridad están bien catalogados: secretos escritos en el código, servicios abiertos a todo internet, contenedores que corren como root (Rahman et al., *The Seven Sins: Security Smells in Infrastructure as Code Scripts*, ICSE 2019). `km infra smells` lee los archivos de tipo `infra` (Terraform, Dockerfiles, pipelines de CI, archivos de Compose, manifiestos de Kubernetes, playbooks de Ansible), diga lo que diga `--kind`, y los lista.

```bash
km infra smells [ruta]
km infra smells --since-ref origin/main --fail-on hard-coded-secret,empty-password   # en CI
km infra smells --format github                                                      # anotaciones en el pull request
```

| Olor | Qué encuentra |
|------|---------------|
| `hard-coded-secret` | un literal asignado a una clave con nombre de secreto (`password`, `db_password`, `clientSecret`, `api_key`, `AWS_SECRET_ACCESS_KEY`), o un valor con la forma de una clave conocida: AWS, GitHub, GitLab, Slack, Stripe, Google, claves privadas. Las variables, interpolaciones y referencias (`var.x`, `${{ secrets.X }}`, `{{ vault_x }}`, `!Ref`) no son literales, ni lo es `id-token: write`, el permiso de un workflow para pedir un token OIDC |
| `empty-password` | una contraseña igual a `""` |
| `admin-by-default` | `user: root`, `runAsUser: 0`, `privileged: true`, `runAsNonRoot: false`, `USER root` como último usuario de un Dockerfile |
| `unrestricted-address` | `0.0.0.0/0` o `::/0` |
| `ci-permissions` | `permissions: write-all`; un workflow de `pull_request_target` que lee el head del pull request y corre su código con los secretos de la base |
| `http-without-tls` | una URL `http://` a un host fuera de la máquina, la red local, `.svc` y los dominios de ejemplo |
| `weak-cryptography` | `md5` o `sha1` en el código |
| `unpinned` | una imagen sin tag o en `latest`, una action no fijada a un commit completo |
| `suspicious-comment` | un comentario con `TODO`, `FIXME`, `HACK`, `XXX`, `bug`, `workaround` o `insecure` |

```
Infrastructure smells — security smells of infrastructure code
────────────────────────────────────────────────────────────────────────────────────
 File                        Line  Smell              Detail
────────────────────────────────────────────────────────────────────────────────────
 terraform/aws/ec2.tf        15    Hard-coded secret  an AWS access key
 terraform/aws/lambda.tf     45    Hard-coded secret  a secret key holds a literal
 terraform/aws/lambda.tf     46    Hard-coded secret  a secret key holds a literal
 terraform/aws/providers.tf  10    Hard-coded secret  a secret key holds a literal
────────────────────────────────────────────────────────────────────────────────────

 29 smells in 12 of 51 files: hard-coded secret 14, unrestricted address 8, unpinned 7
```

La lectura es léxica, línea a línea: los comentarios se distinguen según el formato (`#`, `//` y `/* */` en HCL, con los heredocs como texto; líneas completas en un Dockerfile; `#` fuera de comillas en YAML), y todos los olores salvo el último se buscan solo en el código. Los más graves van primero. Los valores de los secretos nunca se imprimen, en ningún formato: un detalle es un texto fijo que no cita nada del archivo, porque una línea leída sin gramática puede tener un secreto en cualquier parte. El archivo y la línea dicen dónde mirar. El JSON tiene la forma del de [`km smells`](#km-smells----detección-de-code-smells): una entrada por archivo con sus `smells` (`kind`, `line`, `detail`).

| Flag | Descripción |
|------|-------------|
| `--since-ref REF` | Solo los archivos cambiados desde REF, incluidos los cambios sin commitear |
| `--fail-on OLOR,...` | Termina con código 1 cuando encuentra alguno de estos olores |
| `--top N` | Filas de la tabla (por defecto: 20); el JSON lista todos los archivos salvo que se indique |
| `--format {table,json,short,terse,github,codeclimate}` | Formato de salida (por defecto: table). `terse` imprime el número de olores; `github` anota las líneas como warnings (los cinco primeros olores) o notices |

### `km report` -- Informe completo de métricas

Genera un informe de varias secciones que combina todas las métricas estáticas del código en una sola pasada: líneas de código, duplicados, indentación, Halstead, complejidad ciclomática, complejidad cognitiva e índice de mantenibilidad.

```bash
km report [path]
```

Opciones:

| Flag | Descripción |
|------|-------------|
| `--top N` | Muestra solo los N primeros archivos por sección (por defecto: 20) |
| `--min-lines N` | Mínimo de líneas para un bloque duplicado (por defecto: 6). Con cero se desactiva la detección de duplicados. |
| `--full` | Muestra todos los archivos en vez de cortar en los N primeros |
| `--format {table,json,short,terse}` | Formato de salida (por defecto: table) |

## Configuración del proyecto (`.kimun.toml`)

Ejecuta `km init` para analizar tu proyecto y generar un `.kimun.toml` calibrado en un solo paso:

```
$ km init
Analyzing project... done.

Current state:
  avg function length: 38 lines  →  suggested max_lines = 45
  avg param count:     3.2       →  suggested max_params = 4
  dup ratio:           4.1%      →  suggested max_dup_ratio = 5.0
  health score:        B+        →  suggested fail_below = B

Write .kimun.toml with these values? [Y/n]
```

Usa `--yes` para saltarte la pregunta. Agrega `-y` en CI para escribir el archivo sin interacción.

Como alternativa, pon a mano un archivo `.kimun.toml` en la raíz de tu repositorio para fijar los valores por defecto del proyecto para los umbrales y las compuertas de calidad. `km` busca el archivo en la raíz del repositorio git y, si no lo encuentra, en el directorio actual.

Los flags de la línea de comandos siempre tienen precedencia sobre `.kimun.toml`, que a su vez tiene precedencia sobre los valores por defecto incorporados.

```toml
[smells]
max_lines  = 30    # flag functions longer than N body lines (default: 50)
max_params = 3     # flag functions with more than N parameters (default: 4)

[dups]
min_lines      = 8     # minimum block size for duplication detection (default: 6)
                       # also applies to `km report` and `km score`
max_duplicates = 10    # CI gate: fail if duplicate groups exceed N
max_dup_ratio  = 5.0   # CI gate: fail if duplicated-lines ratio exceeds this %

[score]
model      = "cogcom"  # scoring model: cogcom (default), cogcom-0.35 or legacy
fail_below = "B-"      # CI gate: fail if health score is below this grade

[age]
active_days = 60    # files modified within N days are Active (default: 90)
frozen_days = 180   # files not modified for more than N days are Frozen (default: 365)

[tc]
min_degree   = 5    # minimum commits per file to include in coupling analysis (default: 3)
min_strength = 0.5  # only show pairs with coupling strength >= this value

[hotspots]
complexity = "cogcom"  # complexity metric: indent (default), cycom, or cogcom

[map]
llm_friendly = 95  # km map --color-by llm: desde este puntaje un archivo es apto para LLM (por defecto: 95)
llm_risk     = 70  # bajo este puntaje es un riesgo para LLM (por defecto: 70)

[impact]
inert = ["scripts/**"]  # changed files that reach nothing, besides documentation
entry_points = ["**/endpoint.ex"]  # files run rather than used, besides tasks and scripts

[docs]
covers = { "apps/payments/**" = "kb/payments/**", "lib/billing/**" = ["kb/billing.md"] }  # code and the documents that describe it
ignore = ["docs/adr/**"]  # documents that never need to follow the code

[docs.agents.agents]  # what a coding agent reads, for km docs context
files     = ["AGENTS.override.md", "AGENTS.md"]
select    = "first"  # the first one present in a directory, or "all"
max_bytes = 32768    # shared from the repository root down

[exclude]
dirs       = ["vendor", "third_party"]  # directory names, at any depth (as --exclude-dir)
extensions = ["sql", "proto"]           # file extensions (as --exclude-ext)
patterns   = ["legacy/**", "*.min.js"]  # globs from the analyzed directory (as --exclude)
```

`[exclude]` deja fuera de todos los comandos archivos y directorios, además de lo que ya deja `.gitignore`. A diferencia de los demás valores, no cede ante los flags: se suma a `--exclude-dir`, `--exclude-ext` y `--exclude`, y `--list-excluded` muestra lo que deja fuera. Los patrones se comparan con la ruta relativa al directorio analizado, como `--exclude`.

`[kinds]` declara el [tipo](#tipos-de-archivo) de archivos por glob, contra la ruta relativa al directorio analizado, antes de lo que digan su lenguaje y su ruta. Con `separate = true`, la infraestructura deja de medirse como código salvo que `--kind` lo pida.

```toml
[kinds]
separate = false              # true: Terraform y los Dockerfiles no se miden como código (por defecto: false)
docs     = ["notes/**"]       # estos archivos son docs, sea cual sea su extensión
infra    = ["deploy/**/*.yml"]
```

`[walk]` decide en qué entra el recorrido de todos los comandos. Con `submodules = true` lee los [submódulos](#submódulos), como `--submodules`, y con `gitignore = false` lo que [`.gitignore`](#gitignore) deja fuera, como `--no-gitignore`; un flag no puede deshacer la clave.

```toml
[walk]
submodules = false            # true: lee los submódulos, en una ref como en el árbol de trabajo (por defecto: false)
gitignore  = true             # false: lee lo que .gitignore deja fuera, en una ref como en el árbol de trabajo (por defecto: true)
```

`[blame]` decide cómo se lee `git blame` (ver [Quién escribió cada línea](#quién-escribió-cada-línea)). Con `copies = false` no sigue las líneas copiadas entre archivos, como `--no-copies`; el flag no puede volver a activarlo.

```toml
[blame]
copies = true                 # false: no sigue las líneas copiadas entre archivos, más rápido (por defecto: true)
```

Todas las secciones y todos los campos son opcionales: omite los que no necesites. Hay una plantilla completamente documentada en [`.kimun.toml.example`](.kimun.toml.example).

## Características

- Respeta automáticamente las reglas de `.gitignore`, en una ref como en el árbol de trabajo (`--no-gitignore` las desactiva)
- Deja fuera los submódulos, en una ref como en el árbol de trabajo (`--submodules` los lee)
- Elimina archivos repetidos por hash de contenido (los archivos idénticos se cuentan una vez)
- Detecta los lenguajes por la extensión del archivo, por su nombre o por la línea shebang
- Soporta comentarios de bloque anidados (Rust, Haskell, OCaml, etc.)
- Trata los pragmas (p. ej., `{-# LANGUAGE ... #-}` de Haskell) como código
- Las líneas mixtas (código + comentario) se cuentan como código, igual que en `cloc`
- Un marcador de comentario dentro de un string no abre ningún comentario: `let glob = "crates/*";` es una línea de código. Aquí kimun se aparta de `cloc`, que lee el `/*` de un string como el inicio de un comentario de bloque y cuenta como comentario todas las líneas hasta el siguiente `*/`. En código que escribe globs o rutas en strings la diferencia se acumula: sobre el propio código de kimun, tests incluidos, `cloc` cuenta 1.719 líneas de código como comentario. `tokei` las lee como kimun
- Los strings se leen como los escribe cada lenguaje, también cuando abarcan varias líneas: template literals (JavaScript, TypeScript), strings crudos de Go, bloques de texto y strings con `"""` (Java, Kotlin, Swift, Scala, Groovy, Dart), strings verbatim de C# (`@"…"`), strings crudos de C++ (`R"(…)"`), heredocs (Ruby, PHP, shells, Perl), y un string con `"` que sigue más allá de su línea donde el lenguaje lo permite o después de un `\`. Sus líneas son código, contengan los marcadores de comentario que contengan: un `` glob(`${root}/*.js`) `` no abre ningún comentario. Un literal de carácter que contiene una comilla (`'"'`) no abre ningún string, como tampoco una comilla dentro de una expresión regular (JavaScript, TypeScript, Ruby: `/"/`), de un literal con `%` (Ruby: `%w(it's)`, `%r{"}`, cuyos delimitadores se anidan) o de un sigil (Elixir: `~r/"/`, `~c|"|`), la de `$'` y `$"` (Ruby, Perl), ni una que una barra invertida escapa fuera de un string en un shell (`it\'s`). Dentro de las comillas simples de un shell una barra invertida no escapa nada (`'C:\'`), salvo en las comillas ANSI-C (`$'…'`). En un shell `$#` y `${#x}` no son comentario. PHP comenta con `#` además de `//`
- Lee enteras las fuentes en cualquier codificación de 8 bits (Latin-1, Windows-1252): los bytes que no son UTF-8 se reemplazan, no se toman por el fin del archivo
- Descarta la marca de orden de bytes (BOM) con que puede empezar una fuente, como `cloc`, de modo que su primera línea se lee como está escrita: un comentario ahí es una línea de comentario, y un archivo que solo tiene la marca no tiene código

## Lenguajes soportados

| Lenguaje | Extensiones / Nombres de archivo |
|---|---|
| Bourne Again Shell | `.bash` |
| Bourne Shell | `.sh` |
| C | `.c`, `.h` |
| C# | `.cs` |
| C++ | `.cpp`, `.cxx`, `.cc`, `.hpp`, `.hxx`, `.hh` |
| Clojure | `.clj`, `.cljs`, `.cljc`, `.edn` |
| CMake | `.cmake`, `CMakeLists.txt` |
| CSS | `.css` |
| Dart | `.dart` |
| Dockerfile | `Dockerfile` |
| DOS Batch | `.bat`, `.cmd` |
| Elixir | `.ex` |
| EEx | `.eex` |
| Elixir Script | `.exs` |
| Erlang | `.erl`, `.hrl` |
| F# | `.fs`, `.fsi`, `.fsx` |
| Fortran 77 | `.f`, `.for`, `.ftn`, `.f77`, `.pfo` (y en mayúsculas) |
| Fortran 90 | `.f90`, `.F90` |
| Fortran 95 | `.f95`, `.F95` |
| Fortran 2003 | `.f03`, `.F03` |
| Fortran 2008 | `.f08`, `.F08` |
| Go | `.go` |
| Gradle | `.gradle` |
| Groovy | `.groovy` |
| Haskell | `.hs` |
| HTML | `.html`, `.htm` |
| HTML EEx | `.heex` |
| Java | `.java` |
| JavaScript | `.js`, `.mjs`, `.cjs` |
| jq | `.jq` |
| JSON | `.json` |
| JSX | `.jsx` |
| Julia | `.jl` |
| Kaikai | `.kai` |
| Kotlin | `.kt`, `.kts` |
| lex | `.l`, `.lex` |
| Lua | `.lua` |
| Makefile | `.mk`, `Makefile`, `makefile`, `GNUmakefile` |
| Markdown | `.md`, `.markdown` |
| Nim | `.nim` |
| Objective-C | `.m`, `.mm` |
| OCaml | `.ml`, `.mli` |
| Pascal | `.pas`, `.dpr`, `.dpk`, `.lpr`, `.pp`, `.pascal` |
| Perl | `.pl`, `.pm` |
| PHP | `.php` |
| Properties | `.properties` |
| Python | `.py`, `.pyi` |
| R | `.r`, `.R` |
| reStructuredText | `.rst`, `.rest` |
| Ruby | `.rb`, `Rakefile`, `Gemfile` |
| Rust | `.rs` |
| Scala | `.scala`, `.sc`, `.sbt` |
| SQL | `.sql` |
| Swift | `.swift` |
| Terraform | `.tf` |
| Text | `.txt` |
| TOML | `.toml` |
| TypeScript | `.ts`, `.tsx`, `.mts`, `.cts` |
| yacc | `.y`, `.yacc` |
| XML | `.xml`, `.xsl`, `.xslt`, `.svg`, `.fsproj`, `.csproj`, `.vbproj`, `.vcxproj`, `.sln`, `.plist`, `.xaml` |
| YAML | `.yaml`, `.yml` |
| Zig | `.zig` |
| Zsh | `.zsh` |

### Notas específicas por lenguaje

- **Kaikai**: `#[...]` abre un atributo, no un comentario `#`, así que los atributos
  cuentan como código. Los atributos de documentación (`#[doc("...")]`, incluida la
  forma de varias líneas `#[doc("""...""")]`) cuentan como comentarios y se excluyen
  de los análisis de complejidad, de Halstead y de smells.
- **Elixir**: los heredocs de `@moduledoc` y `@doc` (`"""`, `'''` y los sigilos
  `~S"""` y `~s"""`) cuentan como comentarios, como los cuenta cloc, y se excluyen
  de los análisis de complejidad, de Halstead y de smells. Un `@doc "..."` de una
  línea y cualquier otro heredoc cuentan como código.
- **Python**: un string con triple comilla, sobre todo un docstring, cuenta
  como comentario, como lo cuenta cloc: sus líneas son comentario salvo que
  compartan línea con código (`SQL = """` es código, las líneas que siguen son
  comentario).
- **Headers de C y C++**: un `.h` es C++ cuando su texto lo dice (una línea que
  empieza con `namespace`, `template`, `class`, un especificador de acceso,
  `using`, `constexpr`, o cualquier `std::`), y C en otro caso. cloc informa
  todos los headers como `C/C++ Header`; kimun los deja con el lenguaje que los
  analiza.
- **reStructuredText**: una línea que empieza con `..` (una directiva o un
  comentario) cuenta como comentario; cloc cuenta además como comentario las
  líneas indentadas bajo ella.
- **HTML EEx**: `<%!-- --%>` y las líneas que empiezan con `<% #` son
  comentarios, como los cuenta cloc. **EEx**: `<%# %>` es un comentario.
- **Fortran**: la forma libre (`.f90` y posteriores) comenta con `!`; la forma
  fija (`.f`, `.for`, `.f77`) además hace comentario de una línea con `C`, `c` o
  `*` en la primera columna. Las directivas de OpenMP y OpenACC (`!$omp`,
  `C$OMP`, `!$acc`) y la compilación condicional (`!$ `) cuentan como código,
  porque son directivas; cloc las cuenta como comentarios, y en forma libre
  también toma por comentario una línea que empieza con `c` en la primera
  columna (`contains`, `call`). En un string la barra invertida no escapa nada.
  Fortran no distingue mayúsculas de minúsculas, y tampoco lo hacen los análisis
  de complejidad, de Halstead y de smells, aunque los reportes nombran las
  funciones como están escritas. Las funciones son las unidades de programa
  (`subroutine`, `function`, `program`) hasta el `end` que las cierra, con las
  unidades que contienen; las de un bloque `interface` no declaran funciones. La
  anidación cognitiva se lee de las construcciones (`if … then`, `do`, `select`,
  `where`) y del `end` de cada una, no de la sangría, que la forma fija no tiene.
- **Pascal (Delphi, Free Pascal)**: tres clases de comentario: `//`, `{ … }` y
  `(* … *)`; los dos últimos se cierran solo con su propio delimitador. `{$…}` es
  una directiva del compilador y cuenta como código. Los strings van entre
  comillas simples, sin escapes con barra invertida; un delimitador dentro de uno
  no abre comentario (cloc no los distingue, así que suele contar código como
  comentario después de un `'{'` o de un `COUNT(*)`). Pascal no distingue
  mayúsculas de minúsculas, igual que Fortran. Las funciones son las rutinas de la
  implementación (`procedure`, `function`, `constructor`, `destructor`,
  `operator`, métodos de clase), desde su encabezado hasta el `end` de su bloque,
  con sus rutinas locales; las declaraciones de la sección `interface` y de los
  tipos de clase, y las `forward` o `external`, no tienen cuerpo. Los encabezados
  repetidos bajo compilación condicional son una sola rutina. La anidación
  cognitiva se lee de la sangría, dos columnas por nivel.
- **Comentarios y literales en los análisis de código.** Los análisis
  ciclomático, cognitivo, de Halstead y de smells leen cada lenguaje según sus
  reglas: un comentario después del código en una línea (`x = 1; /* if */`) y
  el texto de todo literal no cuentan para nada, así que la prosa y los datos
  incrustados nunca se leen como flujo de control. Son literales los template
  literals, conservando el código de sus `${…}` (JavaScript, TypeScript), los
  strings crudos de Go, los bloques de texto y los strings con `"""` (Java,
  Kotlin, Swift, Scala, Groovy, Dart, Python, Kaikai, Elixir), los strings
  verbatim de C# (`@"…"`), los strings crudos de C++ (`R"(…)"`), los heredocs
  (Ruby, PHP, shells, Perl), los strings que abarcan varias líneas donde el
  lenguaje lo permite y las expresiones regulares de JavaScript. Un lifetime o
  una etiqueta de bucle de Rust (`'outer:`) no es un literal de carácter, en
  un shell un `#` es comentario solo donde empieza una palabra (`$#` y
  `${#x}` son código), y PHP comenta con `#` además de `//`. Las líneas dentro
  de un literal de varias líneas cuentan como código para `km loc`, pero
  quedan fuera de estos análisis.
- **Los strings crudos de Rust** (`r"..."`, `r#"..."#` y las formas con más `#`,
  también con prefijo `b` o `c`) terminan solo en una comilla seguida de tantos `#`
  como los que los abrieron, y abarcan varias líneas. Lo que contienen cuenta como
  código para `km loc`, se parezca a lo que se parezca, y queda fuera de los
  análisis ciclomático, cognitivo, de Halstead y de smells.

## Desarrollo

```bash
cargo build              # compila el binario de depuración
cargo test               # ejecuta todos los tests
cargo clippy             # lint (se exigen cero advertencias)
cargo tarpaulin --out stdout  # informe de cobertura
```

`rust-toolchain.toml` fija la versión de Rust, la misma que usan el CI y los releases; `rustup` la instala en la primera compilación.

## Referencias

Las métricas y metodologías implementadas en Kimün se basan en las siguientes fuentes:

### Libros

- **Adam Tornhill**, *Your Code as a Crime Scene* (Pragmatic Bookshelf, 2015). Base del análisis de hotspots (caps. 4–5), del acoplamiento temporal (cap. 7), de los mapas de conocimiento y la propiedad del código (caps. 8–9), y de la complejidad por indentación como indicador indirecto de la calidad del código.
- **Adam Tornhill**, *Software Design X-Rays* (Pragmatic Bookshelf, 2018). Extiende la metáfora de la escena del crimen con más técnicas de análisis del comportamiento del código.

### Artículos y estándares

- **Maurice H. Halstead**, *Elements of Software Science* (Elsevier, 1977). Define las métricas de operadores y operandos: vocabulario, volumen, dificultad, esfuerzo, bugs estimados y tiempo de desarrollo.
- **Thomas J. McCabe**, "A Complexity Measure", *IEEE Transactions on Software Engineering*, SE-2(4), diciembre de 1976, pp. 308–320. Presenta la complejidad ciclomática como medida de los caminos independientes en el grafo de flujo de control de un programa.
- **Paul Oman & Jack Hagemeister**, "Metrics for Assessing a Software System's Maintainability", *Proceedings of the International Conference on Software Maintenance (ICSM)*, 1992. Fórmula original del índice de mantenibilidad, que combina el volumen de Halstead, la complejidad ciclomática y las líneas de código.
- **Microsoft**, [Code Metrics — Maintainability Index range and meaning](https://learn.microsoft.com/en-us/visualstudio/code-quality/code-metrics-maintainability-index-range-and-meaning). Variante de Visual Studio: normalizada a una escala de 0 a 100, sin el término de peso de los comentarios.
- **Verifysoft**, [Maintainability Index](https://www.verifysoft.com/en_maintainability.html). Fórmula extendida del MI con un componente de peso de los comentarios (MIcw) que premia el código bien comentado.
- **Yasutaka Kamei et al.**, "A Large-Scale Empirical Study of Just-in-Time Quality Assurance" (IEEE TSE 39(6), 2013). Base de las medidas de difusión de `km impact`.
- **Thomas Zimmermann, Andreas Zeller, Peter Weissgerber, Stephan Diehl**, "Mining Version Histories to Guide Software Changes" (IEEE TSE 31(6), 2005). Base del radio lógico de `km impact`.

## El nombre

<p align="center">
  <img src="assets/madu.png" alt="Madu, la mascota de Kimün" width="220">
</p>

*Kimün* significa "conocimiento" o "sabiduría" en mapudungun, la lengua del pueblo mapuche.

La mascota es **Madu**, una pudú que es *machi*: la que guarda el conocimiento de su pueblo. Es hermana de Kalku, la mascota de [kalku](https://github.com/lnds/kalku). Ella explica Kimün en [un video de dos minutos](https://kimun.tools/#video):

<p align="center">
  <a href="https://kimun.tools/#video"><img src="assets/video-es.jpg" alt="Reproducir el video: Madu, la mascota, junto a las palabras 'kimün = conocimiento'" width="720"></a>
</p>

## Licencia

MIT. Mira [LICENSE](LICENSE).

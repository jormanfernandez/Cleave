# tiny_http en Cleave

Esta carpeta contiene el código fuente de `tiny_http` 0.12.0 del registro de Cargo, el manifiesto normalizado, el README y las licencias [MIT](LICENSE-MIT) y [Apache 2.0](LICENSE-APACHE). El proyecto original está en [tiny-http/tiny-http](https://github.com/tiny-http/tiny-http).

Cleave mantiene cuatro cambios locales.

- `src/util/equal_reader.rs` descarta el resto de una transferencia con un búfer fijo de 64 KiB. Incluye una prueba de interrupción con un tamaño declarado grande.
- `src/connection.rs` limita a 30 segundos la espera de lectura y escritura TCP sin actividad.
- `src/lib.rs` limita el trabajo simultáneo a 48 conexiones del servidor local.
- `src/util/mod.rs` elimina una advertencia del compilador.

Al actualizar el paquete, comparar estos archivos con la versión del registro, conservar solo los cambios que sigan haciendo falta y revisar las licencias. Ejecutar `.\scripts\Build.ps1 -LocalRust -Test -NoInstall`. El script prueba el lector por separado porque las pruebas de una dependencia quedan fuera de `cargo test` del binario.

Para volver al registro cuando las garantías sean equivalentes, quitar `path` en la dependencia de `Cargo.toml`, actualizar `Cargo.lock`, trasladar la prueba de transferencia al proyecto y actualizar la ruta en el script de compilación.

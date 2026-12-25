use anyhow::{Context, Result};
use std::{fs, io::Write, path::Path};

const FILE: &str = "language.txt";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Language {
    Es,
    En,
}

impl Language {
    pub fn parse(code: &str) -> Result<Self> {
        match code {
            "es" => Ok(Self::Es),
            "en" => Ok(Self::En),
            _ => anyhow::bail!("Idioma no admitido"),
        }
    }

    pub fn initial() -> Self {
        match option_env!("CLEAVE_DEFAULT_LANGUAGE") {
            Some("en") => Self::En,
            _ => Self::Es,
        }
    }

    pub fn load(home: &Path) -> Self {
        use std::io::Read;
        let mut code = String::new();
        fs::File::open(home.join(FILE))
            .and_then(|f| f.take(3).read_to_string(&mut code))
            .ok()
            .and_then(|_| Self::parse(&code).ok())
            .unwrap_or_else(Self::initial)
    }

    pub fn save(self, home: &Path) -> Result<()> {
        let mut file =
            tempfile::NamedTempFile::new_in(home).context("No se pudo guardar el idioma")?;
        file.write_all(self.pick("es", "en").as_bytes())
            .context("No se pudo guardar el idioma")?;
        file.persist(home.join(FILE))
            .context("No se pudo guardar el idioma")?;
        Ok(())
    }

    pub fn pick<'a>(self, es: &'a str, en: &'a str) -> &'a str {
        match self {
            Self::Es => es,
            Self::En => en,
        }
    }

    // Only localize the UI response. Diagnostics, retry logic and third-party details retain
    // the original error. Match individual causes so filenames are never rewritten.
    pub fn error(self, error: &anyhow::Error) -> String {
        error
            .chain()
            .map(|cause| self.message(&cause.to_string()))
            .collect::<Vec<_>>()
            .join(": ")
    }

    pub fn message(self, raw: &str) -> String {
        let text = match raw {
            "Agregá al menos un clip a la línea de tiempo" => self.pick("Agrega al menos un clip a la línea de tiempo", "Add at least one clip to the timeline"),
            "Ajuste de clip inválido" => self.pick(raw, "Invalid clip setting"),
            "Ajuste de encuadre inválido" => self.pick(raw, "Invalid framing mode"),
            "Ajustes de proyecto inválidos" => self.pick(raw, "Invalid project settings"),
            "Archivo de proyecto inválido o demasiado grande" => self.pick(raw, "Project file is invalid or too large"),
            "Archivo desconocido" => self.pick(raw, "Unknown file"),
            "Área de título inválida" => self.pick(raw, "Invalid title area"),
            "Cantidad de archivos inválida" => self.pick(raw, "Invalid file count"),
            "Carpeta de proyectos inválida" => self.pick(raw, "Invalid projects folder"),
            "Carpeta inválida" => self.pick(raw, "Invalid folder"),
            "Cleave necesita Microsoft Edge para la ventana de edición." => self.pick(raw, "Cleave needs Microsoft Edge to open the editor."),
            "Cleave ocupado. Reintenta en un momento." => self.pick(raw, "Cleave is busy. Try again in a moment."),
            "Cleave se está cerrando" => self.pick(raw, "Cleave is closing"),
            "Clip inválido o duplicado" => self.pick(raw, "Invalid or duplicate clip"),
            "Códec de salida no válido" => self.pick(raw, "Invalid output codec"),
            "Demasiados medios en el proyecto" => self.pick(raw, "Too many media files in the project"),
            "Desenfoque fuera de rango" => self.pick(raw, "Blur out of range"),
            "Destino inválido" => self.pick(raw, "Invalid destination"),
            "Diagnóstico ocupado" => self.pick(raw, "Diagnostics busy"),
            "Duración desconocida" => self.pick(raw, "Unknown duration"),
            "El archivo está vacío" => self.pick(raw, "The file is empty"),
            "El contenido no corresponde a la extensión de la imagen" => self.pick(raw, "Image content does not match the file extension"),
            "El medio se encuentra en una unidad de red" => self.pick(raw, "The media file is on a network drive"),
            "El proyecto supera el límite de medios, pistas o clips" => self.pick(raw, "The project exceeds the media, track or clip limit"),
            "El proyecto supera las 24 horas" => self.pick(raw, "The project exceeds 24 hours"),
            "El proyecto supera los 16 MiB" => self.pick(raw, "Project exceeds 16 MiB"),
            "El tamaño del título no coincide con el de la exportación" => self.pick(raw, "Title dimensions do not match the export"),
            "Elegí al menos un proyecto" => self.pick("Elige al menos un proyecto", "Choose at least one project"),
            "Elegí un nombre nuevo para guardar el PNG" => self.pick("Elige un nombre nuevo para guardar el PNG", "Choose a new name to save the PNG"),
            "Elegí un nombre nuevo. Cleave protege los archivos existentes." => self.pick("Elige un nombre nuevo. Cleave protege los archivos existentes.", "Choose a new name. Cleave protects existing files."),
            "Elegí un PNG de Medios" => self.pick("Elige un PNG de Medios", "Choose a PNG from Media"),
            "Elegí un video para extraer un fotograma" => self.pick("Elige un video para extraer un fotograma", "Choose a video to extract a frame"),
            "Error interno de exportación" => self.pick(raw, "Internal export error"),
            "Espacio de caché en uso. Pausá la reproducción e intentá de nuevo." => self.pick("Espacio de caché en uso. Pausa la reproducción e intenta de nuevo.", "Cache space in use. Pause playback and try again."),
            "Exportación cancelada" => self.pick(raw, "Export cancelled"),
            "Fallo al leer el medio" => self.pick(raw, "Could not read the media"),
            "Falta el archivo local" => self.pick(raw, "Local file missing"),
            "Falta el archivo original" => self.pick(raw, "Original file missing"),
            "Falta el cargador de WebView2" => self.pick(raw, "WebView2 loader missing"),
            "Falta el nombre" => self.pick(raw, "Missing name"),
            "Falta el tamaño" => self.pick(raw, "Missing size"),
            "Falta el título" => self.pick(raw, "Missing title"),
            "Falta el video original" => self.pick(raw, "Original video missing"),
            "Falta LOCALAPPDATA" => self.pick(raw, "Missing LOCALAPPDATA"),
            "Falta stderr de FFmpeg" => self.pick(raw, "Missing FFmpeg error stream"),
            "Falta un archivo en la biblioteca" => self.pick(raw, "A file is missing from the library"),
            "Falta una pista" => self.pick(raw, "Missing track"),
            "Faltan bin/ffmpeg.exe y bin/ffprobe.exe" => self.pick(raw, "Missing bin/ffmpeg.exe or bin/ffprobe.exe"),
            "FFmpeg no generó datos" => self.pick(raw, "FFmpeg produced no data"),
            "Filtro de color inválido" => self.pick(raw, "Invalid color filter"),
            "Formato dañado o incompatible" => self.pick(raw, "Damaged or unsupported format"),
            "Formato inválido" => self.pick(raw, "Invalid format"),
            "Formato no admitido" => self.pick(raw, "Unsupported format"),
            "Frecuencia de video fuera del rango de 1 a 240 fps" => self.pick(raw, "Frame rate must be between 1 and 240 fps"),
            "Ganancia fuera de rango" => self.pick(raw, "Gain out of range"),
            "Guardá la edición rápida como un proyecto nuevo" => self.pick("Guarda la edición rápida como un proyecto nuevo", "Save the quick edit as a new project"),
            "Hay clips superpuestos en una misma pista" => self.pick(raw, "Clips overlap on the same track"),
            "Hay medios en preparación. Volvé a intentar cuando termine la vista previa." => self.pick("Hay medios en preparación. Vuelve a intentar cuando termine la vista previa.", "Media is being prepared. Try again after preview generation finishes."),
            "ID de archivo incorrecto" => self.pick(raw, "Incorrect file ID"),
            "ID de proyecto inválido" => self.pick(raw, "Invalid project ID"),
            "Identificador o ruta de medio inválidos" => self.pick(raw, "Invalid media ID or path"),
            "Idioma no admitido" => self.pick(raw, "Unsupported language"),
            "Importá el archivo antes de usarlo" => self.pick("Importa el archivo antes de usarlo", "Import the file before using it"),
            "La apertura ya no está disponible. Volvé a abrir el proyecto." => self.pick("La apertura ya no está disponible. Vuelve a abrir el proyecto.", "The session expired. Reopen the project."),
            "La lista cambió. Volvé a abrir Proyectos." => self.pick("La lista cambió. Vuelve a abrir Proyectos.", "The list changed. Reopen Projects."),
            "La ruta directa requiere una sola capa de video continua" => self.pick(raw, "Direct encoding requires one continuous video layer"),
            "La ruta no corresponde a un medio local" => self.pick(raw, "The path does not point to a local media file"),
            "La sesión alcanzó su límite de medios. Guardá y reabrí el proyecto." => self.pick("La sesión alcanzó su límite de medios. Guarda y vuelve a abrir el proyecto.", "Session media limit reached. Save and reopen the project."),
            "La vista compatible de este video superaría 1 GiB" => self.pick(raw, "A compatible preview of this video would exceed 1 GiB"),
            "La vista previa excede la cuota de caché" => self.pick(raw, "Preview exceeds the cache quota"),
            "La vista previa supera el límite de 1 GiB" => self.pick(raw, "Preview exceeds the 1 GiB limit"),
            "Los metadatos superan el límite admitido" => self.pick(raw, "Metadata exceeds the supported limit"),
            "Márgenes de recorte inválidos" => self.pick(raw, "Invalid crop margins"),
            "Medio duplicado" => self.pick(raw, "Duplicate media"),
            "Medio generado inválido" => self.pick(raw, "Invalid generated media"),
            "Metadatos de medio inválidos" => self.pick(raw, "Invalid media metadata"),
            "Método inválido" => self.pick(raw, "Invalid method"),
            "Motor de exportación inválido" => self.pick(raw, "Invalid encoder"),
            "No hay salida de progreso" => self.pick(raw, "No progress stream"),
            "No hay un codificador disponible" => self.pick(raw, "No encoder is available"),
            "No se admiten carpetas redirigidas" => self.pick(raw, "Redirected folders are not supported"),
            "No se admiten enlaces a otros archivos" => self.pick(raw, "File links are not supported"),
            "No se conoce el tamaño de la imagen" => self.pick(raw, "Unknown image dimensions"),
            "No se encontró el archivo" => self.pick(raw, "File not found"),
            "No se encontró el archivo original" => self.pick(raw, "Original file not found"),
            "No se encontró el archivo." => self.pick(raw, "File not found."),
            "No se encontró el MP4" => self.pick(raw, "MP4 not found"),
            "No se encontró el PNG en Medios" => self.pick(raw, "PNG not found in Media"),
            "No se pudo abrir el original" => self.pick(raw, "Could not open the original file"),
            "No se pudo bloquear el guardado de proyectos" => self.pick(raw, "Could not lock project saving"),
            "No se pudo crear el editor" => self.pick(raw, "Could not create the editor"),
            "No se pudo ejecutar ffprobe" => self.pick(raw, "Could not run ffprobe"),
            "No se pudo guardar el idioma" => self.pick(raw, "Could not save the language preference"),
            "No se pudo guardar el MP4" => self.pick(raw, "Could not save the MP4"),
            "No se pudo iniciar FFmpeg" => self.pick(raw, "Could not start FFmpeg"),
            "No se pudo iniciar WebView2" => self.pick(raw, "Could not start WebView2"),
            "No se pudo leer el audio" => self.pick(raw, "Could not read the audio"),
            "No se pudo registrar la ventana" => self.pick(raw, "Could not register the window"),
            "No se recibió el archivo completo" => self.pick(raw, "The file was not received in full"),
            "Nombre inválido" => self.pick(raw, "Invalid name"),
            "Nombre o formato no admitido" => self.pick(raw, "Unsupported file name or format"),
            "Nombre o ID de proyecto inválido" => self.pick(raw, "Invalid project name or ID"),
            "Operación desconocida" => self.pick(raw, "Unknown operation"),
            "Operación inválida" => self.pick(raw, "Invalid operation"),
            "Origen no reconocido" => self.pick(raw, "Unrecognized source"),
            "Otra vista previa está usando el espacio disponible. Reintentá en unos instantes." => self.pick("Otra vista previa está usando el espacio disponible. Inténtalo de nuevo en unos instantes.", "Another preview is using the available space. Try again in a moment."),
            "Perfil de exportación inválido" => self.pick(raw, "Invalid export profile"),
            "Pista inexistente" => self.pick(raw, "Track not found"),
            "Pista inválida o duplicada" => self.pick(raw, "Invalid or duplicate track"),
            "Pista o tiempo inválido" => self.pick(raw, "Invalid track or time"),
            "Posición o zoom fuera de rango" => self.pick(raw, "Position or zoom out of range"),
            "Proyecto inválido" => self.pick(raw, "Invalid project"),
            "Recorte inválido" => self.pick(raw, "Invalid crop"),
            "Recurso inválido" => self.pick(raw, "Invalid resource"),
            "Referencia de clip inválida" => self.pick(raw, "Invalid clip reference"),
            "Referencia de título circular" => self.pick(raw, "Circular title reference"),
            "Referencia de título inválida" => self.pick(raw, "Invalid title reference"),
            "Relación de aspecto inválida" => self.pick(raw, "Invalid aspect ratio"),
            "Resolución desconocida" => self.pick(raw, "Unknown resolution"),
            "Este perfil requiere CPU" => self.pick(raw, "This profile requires CPU encoding"),
            "El video sin pérdida requiere H.264" => self.pick(raw, "Lossless video requires H.264"),
            "Filtro de escala inválido" => self.pick(raw, "Invalid scaling filter"),
            "Revisa el tamaño objetivo en MB" => self.pick(raw, "Check the target file size in MB"),
            "El tamaño objetivo es demasiado pequeño para esta duración" => self.pick(raw, "The target size is too small for this duration"),
            "El tamaño objetivo supera el límite de 240 Mb/s" => self.pick(raw, "The target size exceeds the 240 Mb/s limit"),
            "Elige una resolución o dimensiones personalizadas" => self.pick(raw, "Choose a preset resolution or custom dimensions"),
            "Las dimensiones deben mantener la proporción del lienzo" => self.pick(raw, "Dimensions must match the canvas aspect ratio"),
            "El ancho y el alto deben ser pares" => self.pick(raw, "Width and height must be even"),
            "Faltan los datos de la primera pasada" => self.pick(raw, "Missing first pass statistics"),
            "Resolución fuera de rango. Elegí otra proporción o un tamaño menor" => self.pick("Resolución fuera de rango. Elige otra proporción o un tamaño menor", "Resolution out of range. Choose a different aspect ratio or a smaller size"),
            "Se interrumpió la preparación del medio" => self.pick(raw, "Media preparation interrupted"),
            "Se requieren cuatro márgenes de recorte" => self.pick(raw, "Four crop margins are required"),
            "Selección de proyectos inválida" => self.pick(raw, "Invalid project selection"),
            "Sin pistas" => self.pick(raw, "No tracks"),
            "Sin video ni audio compatible" => self.pick(raw, "No supported video or audio"),
            "Solicitud demasiado grande" => self.pick(raw, "Request too large"),
            "Tiempo de clip inválido" => self.pick(raw, "Invalid clip time"),
            "Tiempo fuera del video" => self.pick(raw, "Time outside the video"),
            "Tipo de pista incompatible" => self.pick(raw, "Incompatible track type"),
            "Tipo o dimensiones de medio inválidos" => self.pick(raw, "Invalid media type or dimensions"),
            "Título con codificación inválida" => self.pick(raw, "Invalid title encoding"),
            "Un identificador de medio corresponde a otro archivo" => self.pick(raw, "A media ID belongs to a different file"),
            "Un proyecto cambió en otra ventana. Revisá la lista antes de eliminarlo." => self.pick("Un proyecto cambió en otra ventana. Revisa la lista antes de eliminarlo.", "A project changed in another window. Check the list before deleting it."),
            "Volumen del clip fuera de rango" => self.pick(raw, "Clip volume out of range"),
            "Volumen fuera de rango" => self.pick(raw, "Volume out of range"),
            "Volumen general fuera de rango" => self.pick(raw, "Master volume out of range"),
            "Volvé a soltar los archivos en Cleave" => self.pick("Vuelve a soltar los archivos en Cleave", "Drop the files onto Cleave again"),
            "Ya existe un archivo en el destino" => self.pick(raw, "A file already exists at the destination"),
            "Ya hay una exportación activa" => self.pick(raw, "An export is already running"),
            "Zoom excesivo para este recorte" => self.pick(raw, "Zoom too high for this crop"),
            _ => return self.detail(raw),
        };
        text.to_owned()
    }

    pub fn export_summary(self, summary: String) -> String {
        match self {
            Self::Es => summary,
            Self::En => summary
                .replace("Video sin recodificar", "Video copied without re-encoding")
                .replace(" directo", " direct")
                .replace("AAC estéreo", "Stereo AAC"),
        }
    }

    fn detail(self, raw: &str) -> String {
        if let Some(name) = raw
            .strip_prefix("Cambió el tamaño de ")
            .and_then(|s| s.strip_suffix(". Volvé a importar el archivo antes de exportar"))
        {
            return self.pick(
                &format!("Cambió el tamaño de {name}. Vuelve a importar el archivo antes de exportar"),
                &format!("The size of {name} changed. Import it again before exporting"),
            ).to_owned();
        }
        if let Some((engine, codec)) = raw
            .strip_suffix(". Elegí Automática o CPU.")
            .and_then(|s| s.split_once(" no está disponible para "))
        {
            return self
                .pick(
                    &format!("{engine} no está disponible para {codec}. Elige Automática o CPU."),
                    &format!("{engine} is unavailable for {codec}. Choose Automatic or CPU."),
                )
                .to_owned();
        }
        if self == Self::En {
            for (es, en) in [
                (
                    "No se pudo extraer el fotograma de ",
                    "Could not extract the frame from ",
                ),
                (
                    "No se pudo preparar la vista previa de ",
                    "Could not prepare a preview of ",
                ),
                (
                    "El corte supera la duración de ",
                    "The cut exceeds the duration of ",
                ),
                ("No se encuentra ", "File not found: "),
                ("Falta una pista de audio en ", "Missing audio track in "),
            ] {
                if let Some(name) = raw.strip_prefix(es) {
                    return format!("{en}{name}");
                }
            }
        }
        raw.to_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::studio::Studio;
    use std::sync::Arc;

    #[test]
    fn preference_survives_restart_and_invalid_values_do_not_overwrite_it() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join(FILE);
        let start = || Studio::new(dir.path().into(), dir.path().join("Proyectos")).map(Arc::new);
        let session = start()?;
        assert_eq!(session.language(), Language::initial());
        assert!(!path.exists());
        let code = session.language().pick("en", "es");
        session.api("language", &serde_json::to_vec(code)?)?;
        assert!(session.api("language", br#""xx""#).is_err());
        assert_eq!(fs::read_to_string(&path)?, code);
        assert_eq!(start()?.language(), Language::parse(code)?);
        fs::write(&path, "invalid")?;
        assert_eq!(start()?.language(), Language::initial());
        Ok(())
    }

    #[test]
    fn only_the_presentation_changes() {
        let error = anyhow::anyhow!("No se encuentra Títulos y notas.mp4")
            .context("No se pudo guardar el MP4");
        assert_eq!(
            Language::En.error(&error),
            "Could not save the MP4: File not found: Títulos y notas.mp4"
        );
        assert_eq!(Language::Es.error(&error), format!("{error:#}"));
        assert_eq!(
            Language::Es.message("Elegí un PNG de Medios"),
            "Elige un PNG de Medios"
        );
        assert_eq!(
            Language::En.message("Formato no admitido"),
            "Unsupported format"
        );
        assert_eq!(
            Language::En.message("FFmpeg (1) output"),
            "FFmpeg (1) output"
        );
    }
}

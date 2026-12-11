use std::process::Command;
use std::sync::OnceLock;

use mihiraki_core::{human_size, Compression, Direction, ImageMode, PageFormat, SpreadMode};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Language {
    English,
    Spanish,
}

fn from_tag(tag: &str) -> Option<Language> {
    let primary = tag
        .trim()
        .trim_matches(|c: char| c == '"' || c == ',' || c == '(' || c == ')')
        .split(['-', '_', '.'])
        .next()?
        .to_ascii_lowercase();
    match primary.as_str() {
        "es" => Some(Language::Spanish),
        "en" => Some(Language::English),
        _ => None,
    }
}

fn system_tags() -> Vec<String> {
    let mut tags = Vec::new();
    if cfg!(target_os = "macos") {
        if let Ok(output) = Command::new("defaults")
            .args(["read", "-g", "AppleLanguages"])
            .output()
        {
            tags.extend(
                String::from_utf8_lossy(&output.stdout)
                    .lines()
                    .map(String::from),
            );
        }
    }
    for variable in ["LC_ALL", "LC_MESSAGES", "LANG"] {
        if let Ok(value) = std::env::var(variable) {
            tags.push(value);
        }
    }
    tags
}

pub fn pick(tags: &[String]) -> Language {
    tags.iter()
        .find_map(|tag| from_tag(tag))
        .unwrap_or(Language::English)
}

pub fn language() -> Language {
    static LANGUAGE: OnceLock<Language> = OnceLock::new();
    *LANGUAGE.get_or_init(|| pick(&system_tags()))
}

pub fn text() -> &'static Text {
    match language() {
        Language::English => &ENGLISH,
        Language::Spanish => &SPANISH,
    }
}

pub struct Text {
    pub add_comics: &'static str,
    pub add_folder: &'static str,
    pub check_epub: &'static str,
    pub clear: &'static str,
    pub comics_filter: &'static str,
    pub add_comics_title: &'static str,
    pub add_folder_title: &'static str,
    pub check_epub_title: &'static str,
    pub save_to_title: &'static str,
    pub queue: &'static str,
    pub inspector: &'static str,
    pub output: &'static str,
    pub details: &'static str,
    pub chapters: &'static str,
    pub images: &'static str,
    pub reading: &'static str,
    pub saving: &'static str,
    pub page_layout: &'static str,
    pub reading_order: &'static str,
    pub reading_order_hint: &'static str,
    pub page_size: &'static str,
    pub page_format: &'static str,
    pub page_format_hint: &'static str,
    pub compression: &'static str,
    pub denoise: &'static str,
    pub extra_compression: &'static str,
    pub extra_compression_hint: &'static str,
    pub denoise_hint: &'static str,
    pub double_pages: &'static str,
    pub next_to_each_comic: &'static str,
    pub choose: &'static str,
    pub reset: &'static str,
    pub hide_spine: &'static str,
    pub cover_page: &'static str,
    pub add_to_books: &'static str,
    pub drop_to_add: &'static str,
    pub drop_here: &'static str,
    pub drop_explanation: &'static str,
    pub empty_title: &'static str,
    pub remove: &'static str,
    pub select_a_book: &'static str,
    pub book_details: &'static str,
    pub book_details_description: &'static str,
    pub clear_edits: &'static str,
    pub field_title: &'static str,
    pub field_series: &'static str,
    pub field_volume: &'static str,
    pub field_authors: &'static str,
    pub field_publisher: &'static str,
    pub field_date: &'static str,
    pub field_language: &'static str,
    pub field_summary: &'static str,
    pub anilist_description: &'static str,
    pub prefer_english: &'static str,
    pub auto_anilist: &'static str,
    pub asking_anilist: &'static str,
    pub pick_series: &'static str,
    pub open_page: &'static str,
    pub find_on_anilist: &'static str,
    pub dont_use_anilist: &'static str,
    pub anilist_found_nothing: &'static str,
    pub no_chapters: &'static str,
    pub reading_pages: &'static str,
    pub blank: &'static str,
    pub double_page: &'static str,
    pub page_viewer: &'static str,
    pub view_mode: &'static str,
    pub two_pages: &'static str,
    pub one_page: &'static str,
    pub compare: &'static str,
    pub compare_blank: &'static str,
    pub compare_slider: &'static str,
    pub optimized: &'static str,
    pub optimizing_page: &'static str,
    pub size_reduction: &'static str,
    pub identical: &'static str,
    pub compare_unchanged: &'static str,
    pub zoom_in: &'static str,
    pub zoom_out: &'static str,
    pub fit: &'static str,
    pub previous: &'static str,
    pub next: &'static str,
    pub space_saved: &'static str,
    pub original: &'static str,
    pub check_passed: &'static str,
    pub check_warning: &'static str,
    pub stat_pages: &'static str,
    pub stat_double: &'static str,
    pub stat_blank: &'static str,
    pub stat_chapter: &'static str,
    pub stat_chapters: &'static str,
    pub show_in_finder: &'static str,
    pub convert: &'static str,
    pub stop: &'static str,
    pub stopping: &'static str,
    pub pages_word: &'static str,
    pub updates: &'static str,
    pub check_updates: &'static str,
    pub check_updates_hint: &'static str,
    pub update: &'static str,
    pub updating: &'static str,
    pub update_failed: &'static str,
    pub dismiss: &'static str,
}

impl Text {
    fn is_spanish(&self) -> bool {
        std::ptr::eq(self, &SPANISH)
    }

    pub fn direction(&self, direction: Direction) -> &'static str {
        match (self.is_spanish(), direction) {
            (false, _) => direction.description(),
            (true, Direction::Auto) => "Automático",
            (true, Direction::RightToLeft) => "De derecha a izquierda (manga)",
            (true, Direction::LeftToRight) => "De izquierda a derecha (cómics)",
        }
    }

    pub fn image_mode(&self, mode: ImageMode) -> &'static str {
        match (self.is_spanish(), mode) {
            (false, _) => mode.description(),
            (true, ImageMode::Scale80) => "80%",
            (true, ImageMode::Scale70) => "70% (recomendado)",
            (true, ImageMode::Scale60) => "60% (lo más ligero)",
            (true, ImageMode::Original) => "Original (sin cambios)",
        }
    }

    pub fn page_format(&self, format: PageFormat) -> &'static str {
        match (self.is_spanish(), format) {
            (false, _) => format.description(),
            (true, PageFormat::Jpeg) => "JPEG (rápido)",
            (true, PageFormat::Avif) => "AVIF (lo más ligero)",
        }
    }

    pub fn compression(&self, compression: Compression) -> &'static str {
        match (self.is_spanish(), compression) {
            (false, _) => compression.description(),
            (true, Compression::Compact) => "Compacta (recomendada)",
            (true, Compression::Balanced) => "Equilibrada",
            (true, Compression::Quality) => "Máxima calidad",
        }
    }

    pub fn spreads(&self, spreads: SpreadMode) -> &'static str {
        match (self.is_spanish(), spreads) {
            (false, _) => spreads.description(),
            (true, SpreadMode::Split) => "Dividir en dos páginas enfrentadas",
            (true, SpreadMode::Whole) => "Dejar como una página ancha",
            (true, SpreadMode::Both) => "Dos páginas enfrentadas y luego la ancha",
        }
    }

    pub fn preview_summary(
        &self,
        pages: usize,
        views: usize,
        spreads: usize,
        blanks: usize,
    ) -> String {
        if self.is_spanish() {
            format!(
                "{pages} páginas · {views} vistas · {spreads} dobles · {blanks} en blanco añadidas"
            )
        } else {
            format!("{pages} pages · {views} views · {spreads} double · {blanks} blank added")
        }
    }

    pub fn view_of(&self, number: usize, count: usize) -> String {
        if self.is_spanish() {
            format!("Vista {number} de {count}")
        } else {
            format!("View {number} of {count}")
        }
    }

    pub fn page_of(&self, number: usize, count: usize) -> String {
        if self.is_spanish() {
            format!("Página {number} de {count}")
        } else {
            format!("Page {number} of {count}")
        }
    }

    pub fn page_number(&self, number: usize) -> String {
        if self.is_spanish() {
            format!("pág. {number}")
        } else {
            format!("p. {number}")
        }
    }

    pub fn page_count(&self, count: usize) -> String {
        if self.is_spanish() {
            format!("{count} páginas")
        } else {
            format!("{count} pages")
        }
    }

    pub fn kept_pages(&self, count: usize) -> String {
        if self.is_spanish() {
            format!("{count} página(s) dañadas se dejaron como estaban.")
        } else {
            format!("{count} damaged page(s) were kept as they were.")
        }
    }

    pub fn skipped_pages(&self, count: usize) -> String {
        if self.is_spanish() {
            format!("Se omitieron {count} imagen(es) que Apple Books no puede mostrar.")
        } else {
            format!("Skipped {count} image(s) Apple Books can't show.")
        }
    }

    pub fn queue_summary(&self, books: usize, pending: usize, finished: &[(u64, u64)]) -> String {
        let before: u64 = finished.iter().map(|(input, _)| input).sum();
        let after: u64 = finished.iter().map(|(_, output)| output).sum();
        let spanish = self.is_spanish();
        match (books, finished.is_empty(), spanish) {
            (0, _, false) => "Add comics to begin.".to_string(),
            (0, _, true) => "Añade cómics para empezar.".to_string(),
            (_, true, false) => format!("{books} in the queue, {pending} ready to convert"),
            (_, true, true) => format!("{books} en la cola, {pending} listos para convertir"),
            (_, false, false) => format!(
                "{} converted: {} → {} · {pending} ready to convert",
                finished.len(),
                human_size(before),
                human_size(after)
            ),
            (_, false, true) => format!(
                "{} convertidos: {} → {} · {pending} listos para convertir",
                finished.len(),
                human_size(before),
                human_size(after)
            ),
        }
    }

    pub fn update_available(&self, version: &str) -> String {
        if self.is_spanish() {
            format!("Mihiraki {version} está disponible")
        } else {
            format!("Mihiraki {version} is available")
        }
    }

    pub fn could_not_save_settings(&self, error: &str) -> String {
        if self.is_spanish() {
            format!("No se pudo guardar la configuración: {error}")
        } else {
            format!("Could not save settings: {error}")
        }
    }

    pub fn skipped(&self, problem: &str) -> String {
        if self.is_spanish() {
            format!("Omitido {problem}")
        } else {
            format!("Skipped {problem}")
        }
    }

    pub fn checked(&self, name: &str, result: &str) -> String {
        if self.is_spanish() {
            format!("Revisión de {name}: {result}")
        } else {
            format!("Check {name}: {result}")
        }
    }

    pub fn batch_finished(&self, converted: usize, failed: usize, stopped: bool) -> String {
        match (self.is_spanish(), stopped, failed) {
            (false, true, _) => format!("Stopped after {converted} book(s)"),
            (false, false, 0) => format!("{converted} book(s) ready for Apple Books"),
            (false, false, _) => format!("{converted} converted, {failed} failed"),
            (true, true, _) => format!("Detenido después de {converted} libro(s)"),
            (true, false, 0) => format!("{converted} libro(s) listos para Apple Books"),
            (true, false, _) => format!("{converted} convertidos, {failed} con errores"),
        }
    }
}

pub static ENGLISH: Text = Text {
    add_comics: "Add",
    add_folder: "Folder",
    check_epub: "Check EPUB",
    clear: "Clear",
    comics_filter: "Comics",
    add_comics_title: "Add comics",
    add_folder_title: "Add a folder of comics",
    check_epub_title: "Check the double pages of an EPUB",
    save_to_title: "Save EPUBs to",
    queue: "Queue",
    inspector: "Inspector",
    output: "Output",
    details: "Details",
    chapters: "Chapters",
    images: "Images",
    reading: "Reading",
    saving: "Saving",
    page_layout: "Page layout",
    reading_order: "Reading order",
    reading_order_hint: "Automatic follows ComicInfo.xml or AniList, and reads right to left like manga otherwise.",
    page_size: "Page size",
    page_format: "Format",
    page_format_hint: "AVIF books are a quarter to a third smaller at the same quality, but converting takes about 13 times longer. They need macOS 13 or iOS 16 and later.",
    compression: "Compression",
    denoise: "Smooth scan noise",
    extra_compression: "Extra compression",
    extra_compression_hint: "About 8% smaller books. Converting takes about 3 times longer.",
    denoise_hint: "For noisy scans. Also softens paper textures drawn on purpose.",
    double_pages: "Double pages",
    next_to_each_comic: "Next to each comic",
    choose: "Choose…",
    reset: "Reset",
    hide_spine: "Hide the shadow between pages",
    cover_page: "Show the cover as a page",
    add_to_books: "Add to Apple Books when done",
    drop_to_add: "Drop to add",
    drop_here: "Drop CBZ, CBR or folders here",
    drop_explanation: "Each comic becomes an EPUB where double pages open together and facing pages match the printed book.",
    empty_title: "Your manga, laid out like the printed volume",
    remove: "Remove",
    select_a_book: "Select a book in the queue.",
    book_details: "Book details",
    book_details_description: "Empty fields use the value shown in gray.",
    clear_edits: "Clear my edits",
    field_title: "Title",
    field_series: "Series",
    field_volume: "Volume",
    field_authors: "Authors",
    field_publisher: "Publisher",
    field_date: "Date",
    field_language: "Language",
    field_summary: "Summary",
    anilist_description: "Fill in the series, authors, summary and genres from anilist.co.",
    prefer_english: "Prefer English titles",
    auto_anilist: "Match new books automatically",
    asking_anilist: "Asking AniList…",
    pick_series: "Pick the right series:",
    open_page: "Open page",
    find_on_anilist: "Find on AniList",
    dont_use_anilist: "Don't use AniList",
    anilist_found_nothing: "AniList found nothing",
    no_chapters: "No chapters were found in the file names. The book will have a single chapter.",
    reading_pages: "Reading pages…",
    blank: "blank",
    double_page: "Double page",
    page_viewer: "Page viewer",
    view_mode: "View",
    two_pages: "Two pages",
    one_page: "One page",
    compare: "Compare",
    compare_blank: "This blank page is added by Mihiraki, so there is nothing to compare.",
    compare_slider: "Drag to compare the original and the optimized page",
    optimized: "Optimized",
    optimizing_page: "Optimizing this page with the current settings…",
    size_reduction: "Size reduction",
    identical: "identical",
    compare_unchanged: "This page is already as small as these settings allow, so the book keeps it as it is.",
    zoom_in: "Zoom in",
    zoom_out: "Zoom out",
    fit: "Fit to window",
    previous: "Previous",
    next: "Next",
    space_saved: "less space than the original",
    original: "Original",
    check_passed: "Every double page opens in one view",
    check_warning: "Some pages may not pair as printed",
    stat_pages: "pages",
    stat_double: "double",
    stat_blank: "blank",
    stat_chapter: "chapter",
    stat_chapters: "chapters",
    show_in_finder: "Show in Finder",
    convert: "Convert",
    stop: "Stop",
    stopping: "Stopping…",
    pages_word: "pages",
    updates: "Updates",
    check_updates: "Check for updates automatically",
    check_updates_hint: "Once a day, asks GitHub for the newest version number. Nothing about your files is sent.",
    update: "Update",
    updating: "Updating…",
    update_failed: "Couldn't update here, so the download page is open in your browser.",
    dismiss: "Dismiss",
};

pub static SPANISH: Text = Text {
    add_comics: "Añadir",
    add_folder: "Carpeta",
    check_epub: "Revisar EPUB",
    clear: "Vaciar",
    comics_filter: "Cómics",
    add_comics_title: "Añadir cómics",
    add_folder_title: "Añadir una carpeta de cómics",
    check_epub_title: "Revisar las páginas dobles de un EPUB",
    save_to_title: "Guardar los EPUB en",
    queue: "Cola",
    inspector: "Inspector",
    output: "Salida",
    details: "Datos",
    chapters: "Capítulos",
    images: "Imágenes",
    reading: "Lectura",
    saving: "Guardado",
    page_layout: "Maquetación",
    reading_order: "Sentido de lectura",
    reading_order_hint: "Automático sigue ComicInfo.xml o AniList y, si no, lee de derecha a izquierda como un manga.",
    page_size: "Tamaño de página",
    page_format: "Formato",
    page_format_hint: "Los libros AVIF pesan entre un cuarto y un tercio menos con la misma calidad, pero la conversión tarda unas 13 veces más. Necesitan macOS 13 o iOS 16 o posterior.",
    compression: "Compresión",
    denoise: "Suavizar el ruido del escaneo",
    extra_compression: "Compresión extra",
    extra_compression_hint: "Libros un 8% más ligeros. La conversión tarda unas 3 veces más.",
    denoise_hint: "Para escaneos con ruido. También suaviza texturas de papel intencionales.",
    double_pages: "Páginas dobles",
    next_to_each_comic: "Junto a cada cómic",
    choose: "Elegir…",
    reset: "Restablecer",
    hide_spine: "Ocultar la sombra entre páginas",
    cover_page: "Mostrar la portada como página",
    add_to_books: "Añadir a Apple Books al terminar",
    drop_to_add: "Suelta para añadir",
    drop_here: "Arrastra aquí CBZ, CBR o carpetas",
    drop_explanation: "Cada cómic se convierte en un EPUB donde las páginas dobles se abren juntas y las enfrentadas coinciden con el libro impreso.",
    empty_title: "Tu manga, maquetado como el tomo impreso",
    remove: "Quitar",
    select_a_book: "Selecciona un libro de la cola.",
    book_details: "Datos del libro",
    book_details_description: "Los campos vacíos usan el valor en gris.",
    clear_edits: "Borrar mis cambios",
    field_title: "Título",
    field_series: "Serie",
    field_volume: "Tomo",
    field_authors: "Autores",
    field_publisher: "Editorial",
    field_date: "Fecha",
    field_language: "Idioma",
    field_summary: "Sinopsis",
    anilist_description: "Completa la serie, autores, sinopsis y géneros desde anilist.co.",
    prefer_english: "Preferir títulos en inglés",
    auto_anilist: "Buscar libros nuevos automáticamente",
    asking_anilist: "Consultando AniList…",
    pick_series: "Elige la serie correcta:",
    open_page: "Abrir página",
    find_on_anilist: "Buscar en AniList",
    dont_use_anilist: "No usar AniList",
    anilist_found_nothing: "AniList no encontró nada",
    no_chapters: "No se encontraron capítulos en los nombres de archivo. El libro tendrá un solo capítulo.",
    reading_pages: "Leyendo páginas…",
    blank: "en blanco",
    double_page: "Página doble",
    page_viewer: "Visor de páginas",
    view_mode: "Vista",
    two_pages: "Dos páginas",
    one_page: "Una página",
    compare: "Comparar",
    compare_blank: "Esta página en blanco la añade Mihiraki, así que no hay nada que comparar.",
    compare_slider: "Arrastra para comparar la página original y la optimizada",
    optimized: "Optimizada",
    optimizing_page: "Optimizando esta página con los ajustes actuales…",
    size_reduction: "Reducción",
    identical: "idéntica",
    compare_unchanged: "Esta página ya es tan ligera como permiten estos ajustes, así que el libro la conserva tal cual.",
    zoom_in: "Acercar",
    zoom_out: "Alejar",
    fit: "Ajustar a la ventana",
    previous: "Anterior",
    next: "Siguiente",
    space_saved: "menos espacio que el original",
    original: "Original",
    check_passed: "Todas las páginas dobles se abren en una vista",
    check_warning: "Algunas páginas podrían no emparejarse como en el impreso",
    stat_pages: "páginas",
    stat_double: "dobles",
    stat_blank: "en blanco",
    stat_chapter: "capítulo",
    stat_chapters: "capítulos",
    show_in_finder: "Mostrar en Finder",
    convert: "Convertir",
    stop: "Detener",
    stopping: "Deteniendo…",
    pages_word: "páginas",
    updates: "Actualizaciones",
    check_updates: "Buscar actualizaciones automáticamente",
    check_updates_hint: "Una vez al día, pregunta a GitHub cuál es la versión más reciente. No se envía nada sobre tus archivos.",
    update: "Actualizar",
    updating: "Actualizando…",
    update_failed: "No se pudo actualizar aquí, así que la página de descarga está abierta en tu navegador.",
    dismiss: "Descartar",
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn picks_the_first_supported_preferred_language() {
        let tags = |list: &[&str]| list.iter().map(|tag| tag.to_string()).collect::<Vec<_>>();
        assert_eq!(
            pick(&tags(&["(", "    \"es-PE\",", "    \"en-US\"", ")"])),
            Language::Spanish
        );
        assert_eq!(pick(&tags(&["\"ja-JP\",", "\"en-US\""])), Language::English);
        assert_eq!(pick(&tags(&["es_ES.UTF-8"])), Language::Spanish);
        assert_eq!(pick(&tags(&["fr-FR"])), Language::English);
        assert_eq!(pick(&[]), Language::English);
    }
}

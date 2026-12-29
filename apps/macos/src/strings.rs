//! Every text the user can read. Spanish only for now.

use ritmo_app::{AppError, RepositoryError, UndoKind};
use ritmo_core::DomainError;

pub const APP_NAME: &str = "Ritmo";

pub const TODAY: &str = "Hoy";
pub const INBOX: &str = "Bandeja";
pub const TASKS: &str = "Tareas";
pub const SECTIONS_LABEL: &str = "Secciones";

pub const CAPTURE_PLACEHOLDER: &str = "¿Qué tienes en mente?";
pub const CAPTURE_LABEL: &str = "Captura rápida";
pub const CAPTURE_BUTTON: &str = "Capturar";

pub const PENDING: &str = "Pendientes";
pub const OPEN: &str = "Abiertas";
pub const COMPLETED: &str = "Hechas";
pub const ARCHIVED: &str = "Archivadas";
pub const FILTER_LABEL: &str = "Mostrar";

pub const SUGGESTIONS: &str = "Sugerencias para hoy";
pub const ATTENTION: &str = "Estas obligaciones necesitan atención";
pub const PROPOSAL: &str = "Propuesta para hoy";
pub const RETURNING: &str = "Puedes retomar desde hoy";
pub const NEXT_ACTION: &str = "Próxima acción";
pub const PLAN_OF_TODAY: &str = "Plan de hoy";
pub const NOTHING_FITS: &str = "Ninguna tarea cabe en el tiempo de hoy";
pub const NOTHING_AVAILABLE: &str = "No hay tareas disponibles hoy";
pub const NOTHING_AVAILABLE_TEXT: &str = "Las que tienes están aplazadas o en espera.";
pub const NOTHING_FITS_TEXT: &str =
    "Puedes cambiar el tiempo disponible o definir un paso más corto en alguna tarea.";
pub const NOTHING_LEFT: &str = "No te queda nada elegido para hoy";
pub const NOTHING_LEFT_TEXT: &str = "Puedes parar aquí o pedir otra propuesta.";
pub const REST_IS_SAFE: &str = "El resto sigue guardado en Tareas, sin cambios.";
pub const USE_PLAN: &str = "Usar este plan";
pub const ADJUST: &str = "Ajustar mi plan…";
pub const INBOX_CAPTION: &str = "Lo que has capturado y aún no has aclarado.";
pub const TASKS_CAPTION: &str = "Todas tus tareas.";

pub const EMPTY_TODAY: &str =
    "No tienes tareas abiertas.\nEscribe arriba lo que tengas en mente y pulsa Intro.";
pub const EMPTY_INBOX: &str = "La bandeja está vacía.\nLo que captures aparecerá aquí.";
pub const EMPTY_INBOX_ARCHIVED: &str = "No hay entradas archivadas.";
pub const EMPTY_TASKS_OPEN: &str = "No tienes tareas abiertas.";
pub const EMPTY_TASKS_COMPLETED: &str = "Las tareas que marques como hechas aparecerán aquí.";
pub const EMPTY_TASKS_ARCHIVED: &str = "No hay tareas archivadas.";
pub const LOADING: &str = "Abriendo tus datos…";

pub const CONVERT: &str = "Convertir en tarea…";
pub const COMPLETE: &str = "Hecho";
pub const REOPEN: &str = "Reabrir";
pub const EDIT: &str = "Editar…";
pub const ARCHIVE: &str = "Archivar";
pub const UNARCHIVE: &str = "Recuperar";
pub const ADD_TODAY: &str = "Añadir a hoy";
pub const REMOVE_TODAY: &str = "Quitar de hoy";
pub const MOVE_UP: &str = "Subir";
pub const POSTPONE: &str = "Aplazar a mañana";
pub const STUCK: &str = "Me cuesta empezar";
pub const NEW_TASK: &str = "Nueva tarea…";

pub const EDITOR_CONVERT: &str = "Convertir en tarea";
pub const EDITOR_CREATE: &str = "Nueva tarea";
pub const EDITOR_EDIT: &str = "Editar tarea";
pub const FIELD_ORIGINAL: &str = "Texto original:";
pub const FIELD_TITLE: &str = "Tarea:";
pub const FIELD_TITLE_HINT: &str = "Un verbo y un objeto: «Llamar al dentista»";
pub const FIELD_NEXT: &str = "Primer paso:";
pub const FIELD_NEXT_HINT: &str = "Opcional: «Buscar el teléfono»";
pub const FIELD_MINUTES: &str = "Duración:";
pub const FIELD_MINUTES_HINT: &str = "Opcional, en minutos";
pub const FIELD_DUE: &str = "Fecha límite:";
pub const FIELD_DUE_CHECK: &str = "Vence el";
pub const FIELD_DETAILS: &str = "Notas:";
pub const FIELD_IMPORTANT: &str = "Prioridad:";
pub const FIELD_IMPORTANT_CHECK: &str = "Es importante";
pub const FIELD_NOT_BEFORE: &str = "Aplazada:";
pub const FIELD_NOT_BEFORE_CHECK: &str = "No sugerir hasta el";
pub const FIELD_WAITING: &str = "En espera de:";
pub const FIELD_WAITING_HINT: &str = "Opcional: «Que Ana me envíe el contrato»";

pub const ADJUST_TITLE: &str = "Ajustar mi plan";
pub const ADJUST_TEXT: &str = "Se conserva lo que hayas añadido o movido tú y se propone el resto. No cambia ninguna fecha límite.";
pub const FIELD_CAPACITY: &str = "Tiempo disponible:";
pub const FIELD_CAPACITY_HINT: &str = "Minutos para tareas hoy";
pub const FIELD_MINIMAL: &str = "Día mínimo:";
pub const FIELD_MINIMAL_CHECK: &str = "Solo una prioridad";
pub const ADJUST_SAVE: &str = "Proponer plan";
pub const INVALID_CAPACITY: &str = "Escribe el tiempo disponible en minutos; puede ser 0.";

pub const STUCK_REASON: &str = "¿Qué lo dificulta?";
pub const STUCK_NEEDS_TEXT: &str = "Escribe algo o pulsa Cancelar.";

pub const SAVE: &str = "Guardar";
pub const CANCEL: &str = "Cancelar";
pub const INVALID_MINUTES: &str = "La duración debe ser un número de minutos.";

pub const SHEET_OPEN: &str = "Guarda o cancela estos cambios antes de salir.";
pub const SAVING: &str = "Guardando…";
pub const SAVED: &str = "Guardado.";
pub const CAPTURED: &str = "Guardado en la bandeja.";
pub const DRAFT_KEPT: &str = "Borrador guardado.";
pub const UNDONE: &str = "Acción deshecha.";
pub const WORKER_STOPPED: &str =
    "No se ha guardado: el almacenamiento no está disponible. Cierra y vuelve a abrir Ritmo.";

pub const OPEN_FAILED: &str = "No se han podido abrir tus datos";
pub const RETRY: &str = "Reintentar";
pub const QUIT: &str = "Salir";
pub const DRAFT_LOST_TITLE: &str = "No se ha podido guardar el borrador";
pub const QUIT_ANYWAY: &str = "Salir sin guardarlo";
pub const KEEP_OPEN: &str = "Seguir en Ritmo";

pub const MENU_ABOUT: &str = "Acerca de Ritmo";
pub const MENU_HIDE: &str = "Ocultar Ritmo";
pub const MENU_HIDE_OTHERS: &str = "Ocultar otros";
pub const MENU_SHOW_ALL: &str = "Mostrar todo";
pub const MENU_QUIT: &str = "Salir de Ritmo";
pub const MENU_FILE: &str = "Archivo";
pub const MENU_CAPTURE: &str = "Nueva captura";
pub const MENU_CLOSE: &str = "Cerrar ventana";
pub const MENU_EDIT: &str = "Edición";
pub const MENU_UNDO: &str = "Deshacer";
pub const MENU_UNDO_TYPING: &str = "Deshacer escritura";
pub const MENU_REDO: &str = "Rehacer escritura";
pub const MENU_CUT: &str = "Cortar";
pub const MENU_COPY: &str = "Copiar";
pub const MENU_PASTE: &str = "Pegar";
pub const MENU_SELECT_ALL: &str = "Seleccionar todo";
pub const MENU_ITEM: &str = "Elemento";
pub const MENU_VIEW: &str = "Visualización";
pub const MENU_FULL_SCREEN: &str = "Pantalla completa";
pub const MENU_WINDOW: &str = "Ventana";
pub const MENU_MINIMIZE: &str = "Minimizar";

pub const DUE_TODAY: &str = "vence hoy";
pub const DUE_TOMORROW: &str = "vence mañana";

pub fn minutes(minutes: u16) -> String {
    format!("{minutes} min")
}

pub fn due_on(date: &str) -> String {
    format!("vence el {date}")
}

pub fn was_due_on(date: &str) -> String {
    format!("venció el {date}")
}

pub fn completed_on(date: &str) -> String {
    format!("hecha el {date}")
}

pub fn captured_on(date: &str) -> String {
    format!("capturado el {date}")
}

pub fn first_step(step: &str) -> String {
    format!("Primer paso: {step}")
}

pub fn waiting_for(what: &str) -> String {
    format!("en espera de: {what}")
}

pub fn postponed_until(date: &str) -> String {
    format!("aplazada hasta el {date}")
}

pub const IMPORTANT: &str = "importante";
pub const FITS_TODAY: &str = "cabe hoy";
pub const DONE: &str = "hecha";
pub const IN_PLAN: &str = "en el plan de hoy";
pub const DOES_NOT_FIT: &str = "no cabe en el tiempo de hoy";
pub const NOT_SELECTED: &str = "fuera del plan de hoy";

pub fn provisional_minutes(minutes: u16) -> String {
    format!("{minutes} min provisionales")
}

pub fn priorities(count: usize, max: usize) -> String {
    format!("Tus prioridades ({count} de {max})")
}

pub fn proposal_title(tasks: usize, minutes: u32) -> String {
    match tasks {
        1 => format!("1 tarea · {minutes} min"),
        _ => format!("{tasks} tareas · {minutes} min"),
    }
}

pub fn proposal_text(capacity: u16, budget: u16, deferred: usize) -> String {
    let base = format!("De {capacity} min disponibles se planifican {budget} como máximo.");
    match deferred {
        0 => base,
        1 => format!("{base} 1 tarea no cabe hoy."),
        n => format!("{base} {n} tareas no caben hoy."),
    }
}

pub fn over_budget(minutes: i32) -> String {
    format!("Lo elegido supera en {minutes} min el tiempo planificable. Puedes ajustarlo.")
}

pub fn undo(kind: UndoKind) -> String {
    let action = match kind {
        UndoKind::Capture => "captura",
        UndoKind::Convert => "conversión en tarea",
        UndoKind::CreateTask => "nueva tarea",
        UndoKind::EditTask => "edición",
        UndoKind::CompleteTask => "«Hecho»",
        UndoKind::ReopenTask => "«Reabrir»",
        UndoKind::Archive => "«Archivar»",
        UndoKind::Unarchive => "«Recuperar»",
        UndoKind::Postpone => "aplazamiento",
        UndoKind::ChangePlan => "cambio del plan",
    };
    format!("{MENU_UNDO} {action}")
}

pub fn not_saved(error: &AppError) -> String {
    format!("No se ha guardado. {}", self::error(error))
}

pub fn draft_lost(draft: &str) -> String {
    format!("Si sales ahora se perderá este texto:\n\n{draft}")
}

pub fn error(error: &AppError) -> String {
    match error {
        AppError::Domain(e) => domain_error(e),
        AppError::NotFound => "Ese elemento ya no existe.".into(),
        AppError::NothingToUndo => "No hay nada que deshacer.".into(),
        AppError::Repository(e) => match e {
            RepositoryError::Conflict => {
                "Ese elemento ha cambiado desde entonces y no se ha tocado.".into()
            }
            RepositoryError::NewerSchema { .. } => {
                "Los datos son de una versión más reciente de Ritmo. Actualiza la aplicación; no se ha modificado nada."
                    .into()
            }
            RepositoryError::Corrupt(detail) => format!(
                "El archivo de datos está dañado o no es de Ritmo. No se ha modificado. ({detail})"
            ),
            RepositoryError::Storage(detail) => format!(
                "Comprueba el espacio en disco y los permisos de la carpeta de datos. ({detail})"
            ),
        },
    }
}

pub fn domain_error(error: &DomainError) -> String {
    match error {
        DomainError::EmptyText => "Escribe algo antes de guardar.".into(),
        DomainError::EmptyTitle => "La tarea necesita un título.".into(),
        DomainError::TitleTooLong { max } => {
            format!("El título no puede superar los {max} caracteres; usa las notas para el resto.")
        }
        DomainError::EstimateOutOfRange { max } => {
            format!("La duración debe estar entre 1 y {max} minutos.")
        }
        DomainError::CapacityOutOfRange { max } => {
            format!("El tiempo disponible debe estar entre 0 y {max} minutos.")
        }
        DomainError::PlanFull { max } => {
            format!("Hoy ya tienes {max} prioridades. Quita una para añadir otra.")
        }
        DomainError::InvalidTransition => {
            "Esa acción no es posible en el estado actual del elemento.".into()
        }
    }
}

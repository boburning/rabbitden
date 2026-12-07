use crate::{emit_json, terminal_label};
use clap::{Args, Subcommand};
use rabbitden_core::{LibraryLocation, Result, StudioProject, StudioProjectContext};
use std::num::NonZeroU32;

#[derive(Subcommand)]
pub(crate) enum Request {
    /// Create an independent local draft.
    Create {
        title: String,
        #[command(flatten)]
        context: ProjectContext,
    },
    /// Browse active drafts. Use --archived to browse the archive.
    List {
        #[arg(long)]
        archived: bool,
        #[arg(long, value_name = "PROJECT_ID")]
        after: Option<String>,
        #[arg(long, default_value_t = 50, value_parser = clap::value_parser!(u16).range(1..=100))]
        limit: u16,
    },
    /// Read a project by its stable ID.
    Show { project_id: String },
    /// Move an active draft into the archive.
    Archive { project_id: String },
    /// Return an archived draft to the active inventory.
    Restore { project_id: String },
}

#[derive(Args)]
pub(crate) struct ProjectContext {
    /// A RetroAchievements system ID to record on this draft.
    #[arg(long)]
    system_id: Option<NonZeroU32>,
    /// A RetroAchievements game ID to record on this draft.
    #[arg(long)]
    game_id: Option<NonZeroU32>,
    /// A RetroAchievements set ID to record alongside its game ID.
    #[arg(long, requires = "game_id")]
    set_id: Option<NonZeroU32>,
}

pub(crate) async fn run(location: &LibraryLocation, request: Request, json: bool) -> Result<u8> {
    let project = match request {
        Request::Create { title, context } => {
            location
                .create_studio_project(
                    &title,
                    StudioProjectContext {
                        system_id: context.system_id,
                        game_id: context.game_id,
                        set_id: context.set_id,
                    },
                )
                .await?
        }
        Request::Show { project_id } => location.studio_project(&project_id).await?,
        Request::Archive { project_id } => {
            location
                .set_studio_project_archived(&project_id, true)
                .await?
        }
        Request::Restore { project_id } => {
            location
                .set_studio_project_archived(&project_id, false)
                .await?
        }
        Request::List {
            archived,
            after,
            limit,
        } => {
            let page = location
                .studio_projects(archived, after.as_deref(), limit)
                .await?;
            if json {
                emit_json(&page)?;
            } else {
                let state = if archived { "archived" } else { "active" };
                if page.projects.is_empty() {
                    println!("No {state} Studio projects on this page.");
                }
                for project in &page.projects {
                    println!(
                        "{} ({})",
                        terminal_label(&project.title),
                        project.project_id
                    );
                    print_context(&project.context);
                }
                if let Some(next) = &page.next_after_project_id {
                    println!("Continue with --after {next}.");
                }
            }
            return Ok(0);
        }
    };

    if json {
        emit_json(&project)?;
    } else {
        print_project(&project);
    }
    Ok(0)
}

fn print_project(project: &StudioProject) {
    println!(
        "{} ({})",
        terminal_label(&project.title),
        project.project_id
    );
    print_context(&project.context);
    if let Some(archived_at) = &project.archived_at {
        println!("Archived on {archived_at}");
    } else {
        println!("Active draft");
    }
    println!("Created {}", project.created_at);
    println!("Updated {}", project.updated_at);
}

fn print_context(context: &StudioProjectContext) {
    let references: Vec<_> = [
        context.system_id.map(|id| format!("system {id}")),
        context.game_id.map(|id| format!("game {id}")),
        context.set_id.map(|id| format!("set {id}")),
    ]
    .into_iter()
    .flatten()
    .collect();
    if !references.is_empty() {
        println!("Draft references · {}", references.join(" · "));
    }
}

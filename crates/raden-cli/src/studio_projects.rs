use crate::{emit_json, terminal_label};
use clap::{Args, Subcommand};
use rabbitden_core::{
    LibraryLocation, Result, StudioAttentionItem, StudioPlanSectionEdit, StudioProject,
    StudioProjectContext, StudioProjectEdit, StudioProjectReferenceEdit, StudioSetPlanEdit,
    StudioTriggerStatus, StudioUserTriggerReview, export_studio_user_trigger,
    read_studio_plan_section, review_studio_draft_package, review_studio_user_trigger,
    validate_studio_trigger_file,
};
use std::{
    num::NonZeroU32,
    path::{Path, PathBuf},
};

use rabbitden_core::{
    StudioFixtureExpectation, StudioFixtureObservation, StudioFixtureStatus,
    replay_studio_trigger_fixture,
};

#[derive(Subcommand)]
pub(crate) enum Request {
    /// Check one local serialized trigger with the pinned rcheevos validator.
    ValidateTrigger { file: PathBuf },
    /// Review one quoted trigger replacement in a local User.txt file.
    ReviewUserTrigger(UserTriggerSelection),
    /// Write the reviewed trigger change to an unused User.txt path.
    ExportUserTrigger {
        #[command(flatten)]
        selection: UserTriggerSelection,
        output: PathBuf,
        /// Source SHA-256 from review-user-trigger.
        #[arg(long)]
        source_sha256: String,
        /// Edited output SHA-256 from review-user-trigger.
        #[arg(long)]
        output_sha256: String,
    },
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
    /// Edit the title or references of an active draft.
    Edit {
        project_id: String,
        #[command(flatten)]
        edit: ProjectEditArguments,
    },
    /// Show missing project references and local plan items to review.
    Attention { project_id: String },
    /// Read, edit, or review earlier versions of the project’s private set plan.
    Plan {
        project_id: String,
        #[command(subcommand)]
        change: Option<PlanAction>,
    },
    /// Export a new portable draft package.
    Export {
        project_id: String,
        destination: PathBuf,
        /// Include the saved private set-plan sections.
        #[arg(long)]
        include_plan: bool,
    },
    /// Preview a portable draft without changing the workspace.
    ReviewPackage { file: PathBuf },
    /// Import a reviewed package as a separate active draft.
    Import {
        file: PathBuf,
        /// SHA-256 reported by review-package for this exact file.
        #[arg(long, value_name = "SHA256")]
        reviewed_sha256: String,
    },
    /// Move an active draft into the archive.
    Archive { project_id: String },
    /// Return an archived draft to the active inventory.
    Restore { project_id: String },
    /// Run a synthetic memory fixture using the pinned frame evaluator.
    ReplayTrigger {
        /// File containing one serialized trigger expression.
        trigger: PathBuf,
        /// Versioned local JSON fixture with memory bytes and an expected result.
        fixture: PathBuf,
    },
}

#[derive(Args)]
pub(crate) struct UserTriggerSelection {
    /// Local UTF-8 User.txt document, up to 1 MiB.
    source: PathBuf,
    /// Physical line number of the numbered achievement row.
    line: NonZeroU32,
    /// Text file containing one replacement trigger expression.
    replacement: PathBuf,
}

#[derive(Subcommand)]
pub(crate) enum PlanAction {
    /// List saved revisions, newest first.
    History {
        /// Continue before a revision number shown by the previous page.
        #[arg(long, value_parser = clap::value_parser!(i64).range(1..))]
        before: Option<i64>,
    },
    /// Read the exact text from an earlier revision.
    Revision {
        #[arg(value_parser = clap::value_parser!(i64).range(1..))]
        revision: i64,
    },
    /// Make an earlier revision current and keep the existing plan in history.
    RestoreRevision {
        #[arg(value_parser = clap::value_parser!(i64).range(1..))]
        revision: i64,
    },
    /// Edit either section of an active project’s set plan.
    Edit {
        /// Replace intended coverage from a UTF-8 text file.
        #[arg(long, conflicts_with = "clear_coverage")]
        coverage: Option<PathBuf>,
        /// Clear the saved coverage.
        #[arg(long)]
        clear_coverage: bool,
        /// Replace open questions from a UTF-8 text file.
        #[arg(long, conflicts_with = "clear_open_questions")]
        open_questions: Option<PathBuf>,
        /// Clear the saved questions.
        #[arg(long)]
        clear_open_questions: bool,
    },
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

#[derive(Args)]
pub(crate) struct ProjectEditArguments {
    /// New draft title.
    #[arg(long)]
    title: Option<String>,
    /// New RetroAchievements system ID.
    #[arg(long, conflicts_with = "clear_system_id")]
    system_id: Option<NonZeroU32>,
    /// Clear the saved system reference.
    #[arg(long)]
    clear_system_id: bool,
    /// New RetroAchievements game ID.
    #[arg(long, conflicts_with = "clear_game_id")]
    game_id: Option<NonZeroU32>,
    /// Clear the saved game reference.
    #[arg(long)]
    clear_game_id: bool,
    /// New RetroAchievements set ID.
    #[arg(long, conflicts_with = "clear_set_id")]
    set_id: Option<NonZeroU32>,
    /// Clear the saved set reference.
    #[arg(long)]
    clear_set_id: bool,
}

impl ProjectEditArguments {
    fn edit(&self) -> StudioProjectEdit<'_> {
        use StudioProjectReferenceEdit as Reference;

        let reference = |id, clear| match (id, clear) {
            (Some(id), _) => Reference::Set(id),
            (None, true) => Reference::Clear,
            (None, false) => Reference::Keep,
        };
        StudioProjectEdit {
            title: self.title.as_deref(),
            system_id: reference(self.system_id, self.clear_system_id),
            game_id: reference(self.game_id, self.clear_game_id),
            set_id: reference(self.set_id, self.clear_set_id),
        }
    }
}

pub(crate) async fn run(location: &LibraryLocation, request: Request, json: bool) -> Result<u8> {
    let project = match request {
        Request::ValidateTrigger { .. }
        | Request::ReviewUserTrigger(_)
        | Request::ExportUserTrigger { .. } => unreachable!("local trigger files use no workspace"),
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
        Request::Edit { project_id, edit } => {
            location
                .edit_studio_project(&project_id, edit.edit())
                .await?
        }
        Request::ReplayTrigger { .. } => unreachable!("fixture replays use no workspace"),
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
        Request::Import {
            file,
            reviewed_sha256,
        } => {
            location
                .import_studio_draft_package(&file, &reviewed_sha256)
                .await?
        }
        Request::Attention { project_id } => {
            let attention = location.studio_project_attention(&project_id).await?;
            if json {
                emit_json(&attention)?;
            } else {
                println!(
                    "{} · {}",
                    terminal_label(&attention.title),
                    if attention.archived {
                        "Archived draft"
                    } else {
                        "Active draft"
                    }
                );
                if attention.items.is_empty() {
                    println!(
                        "The saved references and plan sections have no items to review here."
                    );
                }
                for item in attention.items {
                    use StudioAttentionItem as Item;
                    let message = match item {
                        Item::SystemReferenceMissing => "No system reference recorded.",
                        Item::GameReferenceMissing => "No game reference recorded.",
                        Item::CoverageNotRecorded => {
                            "No intended coverage recorded in the set plan."
                        }
                        Item::OpenQuestionsRecorded => {
                            "Review the open questions recorded in the set plan."
                        }
                    };
                    println!("{message}");
                }
            }
            return Ok(0);
        }
        Request::Plan { project_id, change } => {
            let plan = match change {
                None => location.studio_set_plan(&project_id).await?,
                Some(PlanAction::History { before }) => {
                    let page = location.studio_plan_revisions(&project_id, before).await?;
                    if json {
                        emit_json(&page)?;
                    } else {
                        if page.revisions.is_empty() {
                            println!("No plan revisions on this page.");
                        }
                        for revision in page.revisions {
                            let sections =
                                match (revision.has_coverage, revision.has_open_questions) {
                                    (true, true) => "Coverage and open questions",
                                    (true, false) => "Coverage",
                                    (false, true) => "Open questions",
                                    (false, false) => "Both sections cleared",
                                };
                            println!(
                                "Revision {} · {} · {sections}",
                                revision.revision, revision.updated_at
                            );
                        }
                        if let Some(before) = page.next_before {
                            println!("Read the next page with --before {before}.");
                        }
                    }
                    return Ok(0);
                }
                Some(PlanAction::Revision { revision }) => {
                    let plan = location.studio_plan_revision(&project_id, revision).await?;
                    if json {
                        emit_json(&plan)?;
                    } else {
                        println!("Set plan revision {} · {}", plan.revision, plan.updated_at);
                        if plan.coverage.is_none() && plan.open_questions.is_none() {
                            println!("Both sections cleared.");
                        }
                        print_plan_sections(
                            plan.coverage.as_deref(),
                            plan.open_questions.as_deref(),
                        );
                    }
                    return Ok(0);
                }
                Some(PlanAction::RestoreRevision { revision }) => {
                    location
                        .restore_studio_plan_revision(&project_id, revision)
                        .await?
                }
                Some(PlanAction::Edit {
                    coverage,
                    clear_coverage,
                    open_questions,
                    clear_open_questions,
                }) => {
                    let coverage = match coverage {
                        Some(path) => Some(read_studio_plan_section(&path).await?),
                        None => None,
                    };
                    let questions = match open_questions {
                        Some(path) => Some(read_studio_plan_section(&path).await?),
                        None => None,
                    };
                    location
                        .edit_studio_set_plan(
                            &project_id,
                            StudioSetPlanEdit {
                                coverage: plan_section(coverage.as_deref(), clear_coverage),
                                open_questions: plan_section(
                                    questions.as_deref(),
                                    clear_open_questions,
                                ),
                            },
                        )
                        .await?
                }
            };
            if json {
                emit_json(&plan)?;
            } else {
                match &plan.updated_at {
                    Some(updated) => {
                        println!("Set plan for {}", plan.project_id);
                        print_plan_sections(
                            plan.coverage.as_deref(),
                            plan.open_questions.as_deref(),
                        );
                        println!("Updated {}", terminal_label(updated));
                    }
                    None => println!("No set plan saved for this Studio project."),
                }
            }
            return Ok(0);
        }
        Request::ReviewPackage { file } => {
            let review = review_studio_draft_package(&file).await?;
            if json {
                emit_json(&review)?;
            } else {
                println!("{}", terminal_label(&review.draft.title));
                print_context(&review.draft.context);
                if let Some(plan) = &review.draft.plan {
                    println!("Private set plan");
                    print_plan_sections(plan.coverage.as_deref(), plan.open_questions.as_deref());
                }
                println!("Package SHA-256 · {}", review.package_sha256);
                println!("Import creates a separate active draft.");
            }
            return Ok(0);
        }
        Request::Export {
            project_id,
            destination,
            include_plan,
        } => {
            let export = location
                .export_studio_draft_package(&project_id, &destination, include_plan)
                .await?;
            if json {
                emit_json(&export)?;
            } else {
                println!(
                    "Draft package saved to {}.",
                    terminal_label(&export.output.to_string_lossy())
                );
                if include_plan {
                    println!("The file includes the saved private set plan.");
                }
                if let Some(error) = export.directory_sync_error {
                    eprintln!(
                        "Could not sync the output folder · {}",
                        terminal_label(&error)
                    );
                }
            }
            return Ok(0);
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

pub(crate) async fn review_user_trigger(
    selection: &UserTriggerSelection,
    json: bool,
) -> Result<u8> {
    let review =
        review_studio_user_trigger(&selection.source, selection.line, &selection.replacement)
            .await?;
    if json {
        emit_json(&review)?;
    } else {
        print_user_trigger_review(&review);
    }
    Ok(0)
}

pub(crate) async fn export_user_trigger(
    selection: &UserTriggerSelection,
    output: &Path,
    source_sha256: &str,
    output_sha256: &str,
    json: bool,
) -> Result<u8> {
    let export = export_studio_user_trigger(
        &selection.source,
        selection.line,
        &selection.replacement,
        output,
        source_sha256,
        output_sha256,
    )
    .await?;
    if json {
        emit_json(&export)?;
    } else {
        println!(
            "Saved edited User.txt copy · {}",
            terminal_label(&export.output)
        );
        print_user_trigger_review(&export.review);
        if let Some(error) = export.directory_sync_error {
            println!(
                "Could not sync the output directory · {}",
                terminal_label(&error)
            );
        }
    }
    Ok(0)
}

fn print_user_trigger_review(review: &StudioUserTriggerReview) {
    println!(
        "Achievement {} · line {}",
        review.achievement_id, review.line
    );
    if let Some(subset) = review.subset_id {
        println!("Saved subset ID · {subset}");
    }
    println!(
        "Original trigger · {}",
        terminal_label(&review.original_trigger)
    );
    println!(
        "Replacement trigger · {}",
        terminal_label(&review.replacement_trigger)
    );
    println!("Source SHA-256 · {}", review.source_sha256);
    println!("Output SHA-256 · {}", review.output_sha256);
}

pub(crate) async fn validate_trigger(file: &Path, json: bool) -> Result<u8> {
    let check = validate_studio_trigger_file(file).await?;
    if json {
        emit_json(&check)?;
    } else {
        println!("rcheevos {} trigger check", check.engine_version);
        match &check.status {
            StudioTriggerStatus::Valid => println!("The trigger passed the static check."),
            StudioTriggerStatus::SyntaxError { message } => {
                println!("Syntax error: {}", terminal_label(message));
            }
            StudioTriggerStatus::ValidationFinding { message } => {
                println!("Validation finding: {}", terminal_label(message));
            }
        }
    }
    Ok(u8::from(!matches!(
        check.status,
        StudioTriggerStatus::Valid
    )))
}

fn plan_section(text: Option<&str>, clear: bool) -> StudioPlanSectionEdit<'_> {
    match (text, clear) {
        (Some(text), _) => StudioPlanSectionEdit::Set(text),
        (None, true) => StudioPlanSectionEdit::Clear,
        (None, false) => StudioPlanSectionEdit::Keep,
    }
}

fn print_plan_sections(coverage: Option<&str>, open_questions: Option<&str>) {
    for (heading, content) in [
        ("Intended coverage", coverage),
        ("Open questions", open_questions),
    ] {
        if let Some(content) = content {
            println!("{heading}");
            for line in content.lines() {
                println!("  | {}", terminal_label(line));
            }
        }
    }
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

pub(crate) async fn replay_trigger(trigger: &Path, fixture: &Path, json: bool) -> Result<u8> {
    use StudioFixtureExpectation as Expectation;
    use StudioFixtureObservation as Observation;
    use StudioFixtureStatus as Status;

    let replay = replay_studio_trigger_fixture(trigger, fixture).await?;
    if json {
        emit_json(&replay)?;
    } else {
        let status = match replay.status {
            Status::Pass => "Pass",
            Status::Fail => "Fail",
            Status::NotRun => "Not run",
            Status::Unsupported => "Unsupported",
        };
        println!(
            "Synthetic fixture · {status} · rcheevos {}",
            replay.engine_version
        );
        println!("Trigger SHA-256 · {}", replay.trigger_sha256);
        println!("Fixture SHA-256 · {}", replay.fixture_sha256);
        match replay.expectation {
            Expectation::NoTrigger => println!("Expected no trigger."),
            Expectation::TriggerOnFrame { frame } => {
                println!("Expected a trigger on frame {frame}.")
            }
        }
        match &replay.observation {
            Observation::NoTrigger => println!("No trigger occurred in the fixture."),
            Observation::Triggered { frame } => println!("Trigger occurred on frame {frame}."),
            Observation::MissingMemory {
                frame,
                address,
                width,
            } => {
                println!(
                    "Frame {frame} needs {width} bytes at address 0x{address:08x} outside the fixture."
                );
            }
            Observation::SyntaxError { message } => {
                println!("Trigger syntax error · {}", terminal_label(message));
            }
            Observation::EngineUnavailable => println!("The trigger evaluator could not start."),
            Observation::UnsupportedFunction => {
                println!("The fixture evaluator cannot run legacy function operands.");
            }
        }
    }
    Ok(u8::from(replay.status != Status::Pass))
}

use std::{ffi::OsStr, fmt::Write, sync::OnceLock, time::Duration};

use clap::Parser;
use clap_complete::CompletionCandidate;
use futures::TryStreamExt;
use ora::{
    AdminClient, JobFilters, JobTypeId, ScheduleFilters, ScheduleStatus,
    execution::ExecutionStatus, proto::admin::v1::admin_service_client::AdminServiceClient,
};
use tokio::time::timeout;
use tonic::transport::Endpoint;

use crate::commands::{jobs::JobStatus, schedules::ScheduleStatusArg};

pub(crate) fn complete_active_job_id(_: &OsStr) -> Vec<CompletionCandidate> {
    job_id_completions(true)
}

pub(crate) fn complete_any_job_id(_: &OsStr) -> Vec<CompletionCandidate> {
    job_id_completions(false)
}

fn job_id_completions(active_only: bool) -> Vec<CompletionCandidate> {
    #[derive(Parser)]
    #[command(ignore_errors(true))]
    struct OraArgs {
        #[arg(long = "type", global = true)]
        job_type_id: Option<String>,
    }

    let job_type_id = OraArgs::try_parse_from(std::env::args().skip(2))
        .ok()
        .and_then(|args| JobTypeId::new(args.job_type_id?).ok());

    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
        .block_on(async move {
            let Some(client) = completion_client() else {
                return vec![];
            };

            let mut filters = JobFilters::all();

            if active_only {
                filters = filters.active_only();
            }

            if let Some(job_type_id) = job_type_id {
                filters.job_type_ids = Some(vec![job_type_id]);
            }

            let mut jobs = timeout(
                Duration::from_secs(10),
                client
                    .list_jobs(filters, ora::JobOrderBy::CreatedAtDesc, Some(50))
                    .map_ok(|j| {
                        (
                            j.id(),
                            j.raw_cached()
                                .unwrap()
                                .job
                                .as_ref()
                                .unwrap()
                                .job_type_id
                                .clone(),
                            JobStatus::from(ExecutionStatus::from(
                                j.raw_cached().unwrap().executions.last().unwrap().status(),
                            )),
                            j.raw_cached()
                                .unwrap()
                                .job
                                .as_ref()
                                .unwrap()
                                .labels
                                .iter()
                                .fold(String::new(), |mut acc, label| {
                                    if !acc.is_empty() {
                                        acc.push(',');
                                    }

                                    write!(&mut acc, "{}={}", label.key, label.value).unwrap();
                                    acc
                                }),
                        )
                    })
                    .try_collect::<Vec<_>>(),
            )
            .await
            .unwrap()
            .unwrap();

            jobs.sort_by_key(|(a, ..)| *a);

            let mut candidates = Vec::with_capacity(jobs.len());

            for (i, (job_id, job_type, status, mut labels)) in jobs.into_iter().enumerate() {
                if !labels.is_empty() {
                    labels = format!(" [{labels}]");
                }

                candidates.push(
                    CompletionCandidate::new(job_id.to_string())
                        .help(Some(format!("{job_type} ({status}){labels}").into()))
                        .display_order(Some(i)),
                );
            }

            candidates
        })
}

pub(crate) fn complete_any_schedule_id(_: &OsStr) -> Vec<CompletionCandidate> {
    schedule_id_completions(false)
}

fn schedule_id_completions(active_only: bool) -> Vec<CompletionCandidate> {
    #[derive(Parser)]
    #[command(ignore_errors(true))]
    struct OraArgs {
        #[arg(long = "type", global = true)]
        job_type_id: Option<String>,
    }

    let job_type_id = OraArgs::try_parse_from(std::env::args().skip(2))
        .ok()
        .and_then(|args| JobTypeId::new(args.job_type_id?).ok());

    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
        .block_on(async move {
            let Some(client) = completion_client() else {
                return vec![];
            };

            let mut filters = ScheduleFilters::all();

            if active_only {
                filters = filters.active_only();
            }

            if let Some(job_type_id) = job_type_id {
                filters.job_type_ids = Some(vec![job_type_id]);
            }

            let mut jobs = timeout(
                Duration::from_secs(10),
                client
                    .list_schedules(filters, ora::ScheduleOrderBy::CreatedAtDesc, Some(50))
                    .map_ok(|s| {
                        (
                            s.id(),
                            s.raw_cached()
                                .unwrap()
                                .schedule
                                .as_ref()
                                .unwrap()
                                .job_template
                                .as_ref()
                                .unwrap()
                                .job_type_id
                                .clone(),
                            ScheduleStatusArg::from(ScheduleStatus::from(
                                s.raw_cached().unwrap().status(),
                            )),
                            s.raw_cached()
                                .unwrap()
                                .schedule
                                .as_ref()
                                .unwrap()
                                .labels
                                .iter()
                                .fold(String::new(), |mut acc, label| {
                                    if !acc.is_empty() {
                                        acc.push(',');
                                    }

                                    write!(&mut acc, "{}={}", label.key, label.value).unwrap();
                                    acc
                                }),
                        )
                    })
                    .try_collect::<Vec<_>>(),
            )
            .await
            .unwrap()
            .unwrap();

            jobs.sort_by_key(|(a, ..)| *a);

            let mut candidates = Vec::with_capacity(jobs.len());

            for (i, (job_id, job_type, status, mut labels)) in jobs.into_iter().enumerate() {
                if !labels.is_empty() {
                    labels = format!(" [{labels}]");
                }

                candidates.push(
                    CompletionCandidate::new(job_id.to_string())
                        .help(Some(format!("{job_type} ({status}){labels}").into()))
                        .display_order(Some(i)),
                );
            }

            candidates
        })
}

pub(crate) fn complete_job_type(_: &OsStr) -> Vec<CompletionCandidate> {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
        .block_on(async move {
            let Some(client) = completion_client() else {
                return vec![];
            };

            let mut job_types = timeout(Duration::from_secs(10), client.list_job_types())
                .await
                .unwrap()
                .unwrap();

            job_types.sort_by(|a, b| a.id.as_str().cmp(b.id.as_str()));

            let mut candidates = Vec::with_capacity(job_types.len());

            for (i, job_type) in job_types.into_iter().enumerate() {
                candidates.push(
                    CompletionCandidate::new(job_type.id.to_string())
                        .help(job_type.description.map(Into::into))
                        .display_order(Some(i)),
                );
            }

            candidates
        })
}

/// The function creating the client for completions, set by [`crate::set_completion_client`].
pub(crate) static COMPLETION_CLIENT: OnceLock<fn() -> Option<AdminClient>> = OnceLock::new();

/// Create the client for completions, must be called within a tokio runtime.
///
/// Uses the function set by [`crate::set_completion_client`] if any,
/// otherwise connects to the URL from [`get_ora_url`].
fn completion_client() -> Option<AdminClient> {
    if let Some(create_client) = COMPLETION_CLIENT.get() {
        return create_client();
    }

    let url = get_ora_url()?;

    Some(AdminClient::new(AdminServiceClient::new(
        Endpoint::from_shared(url).ok()?.connect_lazy(),
    )))
}

/// Get the ora URL for completions.
///
/// Tries to look for an `--url` arg,
/// as well as the `ORA_URL` env var.
fn get_ora_url() -> Option<String> {
    #[derive(Parser)]
    #[command(ignore_errors(true))]
    struct OraArgs {
        #[arg(long, global = true)]
        url: Option<String>,
    }

    OraArgs::try_parse_from(std::env::args().skip(2))
        .ok()
        .and_then(|args| args.url)
        .or_else(|| std::env::var("ORA_URL").ok())
}

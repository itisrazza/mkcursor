//! The Roles view: every role each target has, which cursor fills it and
//! why, and claims to change that.

use leptos::prelude::*;
use mkcursor::{
    roles::Reason,
    target::{RoleInfo, Target},
};

use crate::state::{Analysis, Ctx};

/// One role of the shown target.
#[derive(Clone, PartialEq)]
struct RoleRow {
    info: RoleInfo,
    fill: Option<(String, Reason)>,
    /// Cursors claiming the role with `target.<key>`.
    claimed_by: Vec<String>,
}

fn rows(analysis: &Analysis, target: Target) -> Vec<RoleRow> {
    let plan = analysis.plan(target);
    target
        .roles()
        .into_iter()
        .map(|info| RoleRow {
            fill: plan
                .iter()
                .find(|row| row.role == info.name)
                .and_then(|row| row.fill.clone()),
            claimed_by: claimants(analysis, target, info.name),
            info,
        })
        .collect()
}

fn claimants(analysis: &Analysis, target: Target, role: &str) -> Vec<String> {
    analysis
        .definitions
        .iter()
        .filter(|(_, definition)| {
            definition
                .target
                .get(target.key())
                .is_some_and(|roles| roles.names().iter().any(|name| name == role))
        })
        .map(|(name, _)| name.clone())
        .collect()
}

fn claims_of(analysis: &Analysis, target: Target, cursor: &str) -> Vec<String> {
    analysis
        .definitions
        .get(cursor)
        .and_then(|definition| definition.target.get(target.key()))
        .map(|roles| roles.names().to_vec())
        .unwrap_or_default()
}

fn reason_class(reason: &Reason) -> &'static str {
    match reason {
        Reason::Assigned => "good",
        Reason::Explicit => "claim",
        Reason::Fallback(_) => "warning",
    }
}

#[component]
pub fn RolesView() -> impl IntoView {
    let ctx = expect_context::<Ctx>();
    let target = RwSignal::new(Target::Windows);
    let role = RwSignal::new(None::<&'static str>);
    let filter = RwSignal::new(String::new());

    let coverage = move |target: Target| {
        ctx.analysis.with(|analysis| {
            analysis.as_ref().map_or((0, 0), |analysis| {
                let plan = analysis.plan(target);
                (
                    plan.iter().filter(|row| row.fill.is_some()).count(),
                    plan.len(),
                )
            })
        })
    };
    let table = move || {
        let filter = filter.get().to_lowercase();
        ctx.analysis
            .with(|analysis| {
                analysis
                    .as_ref()
                    .map(|analysis| rows(analysis, target.get()))
            })
            .unwrap_or_default()
            .into_iter()
            .filter(|row| {
                filter.is_empty()
                    || row.info.name.contains(&filter)
                    || row
                        .fill
                        .as_ref()
                        .is_some_and(|(cursor, _)| cursor.contains(&filter))
            })
            .collect::<Vec<_>>()
    };

    view! {
        <div class="roles">
            <aside class="panel left">
                <div class="section-title bar">"Targets"</div>
                <div class="list">
                    {Target::ALL.iter().map(|&each| view! {
                        <button class="target-row row" class:selected=move || target.get() == each
                            on:click=move |_| { target.set(each); role.set(None); }>
                            <span class="strong">{each.name()}</span>
                            <span class="mono small muted">{move || { let (filled, all) = coverage(each); format!("{filled} / {all}") }}</span>
                            <span class="meter"><span class="meter-fill" style=move || {
                                let (filled, all) = coverage(each);
                                format!("width:{}%", (filled * 100).checked_div(all).unwrap_or(0))
                            }></span></span>
                            <span class="muted small">{each.description()}</span>
                        </button>
                    }).collect_view()}
                </div>
                <p class="note">
                    "Each role takes the cursor whose "<span class="mono">"assign"</span>
                    " matches it, else a fallback. A cursor's "<span class="mono">"target.<key>"</span>
                    " claim beats both. The web uses assignments as they are, so it has nothing to claim."
                </p>
            </aside>
            <section class="centre">
                <div class="pane-header">
                    <span class="section-title">{move || format!("{} roles", target.get().name())}</span>
                    <span class="muted small">{move || { let (filled, all) = coverage(target.get()); format!("{filled} of {all} filled") }}</span>
                    <span class="spacer"></span>
                    <input class="input small" placeholder="Filter" aria-label="Filter roles" prop:value=filter
                        on:input=move |ev| filter.set(event_target_value(&ev))/>
                </div>
                <div class="table-scroll">
                    <table class="table">
                        <thead>
                            <tr><th>"Role"</th><th>"Filled by"</th><th>"Why"</th><th>"Takes"</th><th>"Meaning"</th></tr>
                        </thead>
                        <tbody>
                            <For each=table key=|row| (row.info.name, row.fill.as_ref().map(|(cursor, reason)| format!("{cursor} {reason}")), row.claimed_by.clone()) children=move |row| {
                                let name = row.info.name;
                                let cursor = row.fill.as_ref().map(|(cursor, _)| cursor.clone());
                                view! {
                                    <tr class="clickable" class:selected=move || role.get() == Some(name)
                                        class:unfilled=row.fill.is_none()
                                        on:click=move |_| role.set(Some(name))>
                                        <td class="mono">{name}</td>
                                        <td class="mono strong">{cursor.clone().unwrap_or_else(|| "—".into())}</td>
                                        <td>{row.fill.as_ref().map(|(_, reason)| view! {
                                            <span class=reason_class(reason)>{reason.to_string()}</span>
                                        })}</td>
                                        <td class="mono small muted">{
                                            if row.info.sources.is_empty() { "claim only".to_string() }
                                            else { row.info.sources.iter().map(|a| a.name()).collect::<Vec<_>>().join(", ") }
                                        }</td>
                                        <td class="small muted">{row.info.description}</td>
                                    </tr>
                                }
                            }/>
                        </tbody>
                    </table>
                </div>
            </section>
            <aside class="panel right">
                {move || match role.get() {
                    None => view! { <p class="empty">"Select a role to see what fills it and claim it for another cursor."</p> }.into_any(),
                    Some(name) => view! { <RoleInspector target=target.get() role=name/> }.into_any(),
                }}
            </aside>
        </div>
    }
}

#[component]
fn RoleInspector(target: Target, role: &'static str) -> impl IntoView {
    let ctx = expect_context::<Ctx>();
    let Some(analysis) = ctx.analysis.get_untracked() else {
        return ().into_any();
    };
    let Some(row) = rows(&analysis, target)
        .into_iter()
        .find(|row| row.info.name == role)
    else {
        return ().into_any();
    };

    // Which cursors could fill it, best first, with why.
    let candidates: Vec<(String, String)> = row
        .info
        .sources
        .iter()
        .enumerate()
        .flat_map(|(rank, assignment)| {
            let analysis = analysis.clone();
            analysis
                .project
                .iter()
                .flat_map(|project| project.cursors.iter())
                .filter(|(_, cursor)| cursor.assignment == Some(*assignment))
                .map(|(name, _)| {
                    let why = if rank == 0 {
                        format!("assign = \"{}\"", assignment.name())
                    } else {
                        format!("fallback: assign = \"{}\"", assignment.name())
                    };
                    (name.clone(), why)
                })
                .collect::<Vec<_>>()
        })
        .collect();

    let cursors: Vec<String> = analysis.definitions.keys().cloned().collect();
    let claimant = row.claimed_by.first().cloned().unwrap_or_default();
    let claimable = target.has_own_roles();
    let analysis_for_claim = analysis.clone();
    let claim = move |ev| {
        let chosen = event_target_value(&ev);
        let analysis = analysis_for_claim.clone();
        ctx.edit(|document| {
            // One cursor claims a role at most: take it from the others.
            for (cursor, _) in &analysis.definitions {
                let claims = claims_of(&analysis, target, cursor);
                let has = claims.iter().any(|claim| claim == role);
                let wants = *cursor == chosen;
                if has == wants {
                    continue;
                }
                let mut next: Vec<&str> = claims
                    .iter()
                    .map(String::as_str)
                    .filter(|claim| *claim != role)
                    .collect();
                if wants {
                    next.push(role);
                }
                document.set_claims(cursor, target, &next)?;
            }
            Ok(())
        });
    };

    view! {
        <div class="section-title bar">{format!("{} · ", target.name())}<span class="mono">{role}</span></div>
        <div class="fields">
            <span class="muted">"Filled by"</span>
            <span class="mono strong">{row.fill.as_ref().map(|(cursor, _)| cursor.clone()).unwrap_or_else(|| "nothing".into())}</span>
            <span class="muted">"Because"</span>
            <span>{row.fill.as_ref().map(|(_, reason)| reason.to_string()).unwrap_or_else(|| "no cursor matches".into())}</span>
            {row.info.description.map(|description| view! {
                <span class="muted">"Meaning"</span><span>{description}</span>
            })}
        </div>
        <div class="section-title bar">"Candidates"</div>
        {if candidates.is_empty() {
            view! { <p class="note">{if row.info.sources.is_empty() {
                "Only a claim fills this role: the target has it, CSS doesn't."
            } else {
                "No cursor is assigned anything this role takes."
            }}</p> }.into_any()
        } else {
            view! {
                <table class="table compact">
                    <tbody>
                        {candidates.into_iter().map(|(name, why)| {
                            let selected = name.clone();
                            view! {
                                <tr class="clickable" on:click=move |_| {
                                    ctx.selected.set(Some(selected.clone()));
                                    ctx.view.set(crate::state::View::Cursors);
                                }>
                                    <td class="mono strong">{name}</td>
                                    <td class="mono small muted">{why}</td>
                                </tr>
                            }
                        }).collect_view()}
                    </tbody>
                </table>
            }.into_any()
        }}
        <div class="section-title bar">"Claim"</div>
        {if claimable {
            view! {
                <div class="fields">
                    <label for="role-claim">"Claimed by"</label>
                    <select id="role-claim" class="input mono" on:change=claim>
                        <option value="" selected=claimant.is_empty()>"no claim: follow assignments"</option>
                        {cursors.into_iter().map(|cursor| {
                            let selected = cursor == claimant;
                            view! { <option value=cursor.clone() selected=selected>{cursor.clone()}</option> }
                        }).collect_view()}
                    </select>
                </div>
                <p class="note">"Writes "<span class="mono">{format!("target.{} = \"{role}\"", target.key())}</span>" on the cursor you pick."</p>
            }.into_any()
        } else {
            view! { <p class="note">"The web uses each cursor's assignment directly, so there's nothing to claim."</p> }.into_any()
        }}
    }
    .into_any()
}

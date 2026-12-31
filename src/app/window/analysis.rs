use super::*;

pub(super) struct LearningAnalysisRequest {
    pub(super) generation: u64,
    pub(super) document_id: u64,
    pub(super) revision: u64,
    pub(super) line: usize,
    pub(super) contents: Arc<String>,
    pub(super) language: Language,
    pub(super) runtime_diagnostics: Option<Arc<[execution::ExecutionDiagnostic]>>,
    pub(super) editor_diagnostics: Option<Arc<[EditorDiagnostic]>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct LearningSourceIdentity {
    document_id: u64,
    revision: u64,
    language: Language,
}

impl LearningAnalysisRequest {
    fn source_identity(&self) -> LearningSourceIdentity {
        LearningSourceIdentity {
            document_id: self.document_id,
            revision: self.revision,
            language: self.language,
        }
    }
}

pub(super) struct DiagnosticsAnalysisRequest {
    pub(super) identity: AnalysisIdentity,
    pub(super) source_name: String,
    pub(super) source_path: Option<PathBuf>,
    pub(super) contents: Arc<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct LearningAnalysisIdentity {
    pub(super) generation: u64,
    pub(super) document_id: u64,
    pub(super) revision: u64,
    pub(super) line: usize,
    pub(super) language: Language,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct CurrentLearningAnalysis {
    pub(super) generation: u64,
    pub(super) active_document_id: Option<u64>,
    pub(super) learning_document_id: Option<u64>,
    pub(super) revision: u64,
    pub(super) line: usize,
    pub(super) language: Option<Language>,
}

pub(super) fn merge_editor_diagnostics(hint: &mut LearningHint, diagnostics: &[EditorDiagnostic]) {
    if diagnostics.iter().any(|diagnostic| {
        matches!(
            diagnostic.category,
            diagnostics::DiagnosticCategory::Lexical | diagnostics::DiagnosticCategory::Syntax
        )
    }) {
        hint.problems.retain(|problem| {
            !(problem.kind == crate::features::learning::LearningProblemKind::Syntax
                && problem.text
                    == crate::features::learning::LearningProblemText::InterpreterDiagnostic)
        });
    }

    for diagnostic in diagnostics
        .iter()
        .filter(|diagnostic| diagnostic.line == hint.line)
    {
        let severity = match diagnostic.severity {
            diagnostics::DiagnosticSeverity::Error => {
                crate::features::learning::LearningSeverity::Error
            }
            diagnostics::DiagnosticSeverity::Warning => {
                crate::features::learning::LearningSeverity::Warning
            }
            diagnostics::DiagnosticSeverity::Information
            | diagnostics::DiagnosticSeverity::Hint => {
                continue;
            }
        };
        let kind = match diagnostic.category {
            diagnostics::DiagnosticCategory::Lexical | diagnostics::DiagnosticCategory::Syntax => {
                crate::features::learning::LearningProblemKind::Syntax
            }
            diagnostics::DiagnosticCategory::Type => {
                crate::features::learning::LearningProblemKind::Type
            }
            diagnostics::DiagnosticCategory::Runtime => {
                crate::features::learning::LearningProblemKind::Runtime
            }
            diagnostics::DiagnosticCategory::StaticAnalysis => {
                crate::features::learning::LearningProblemKind::StaticAnalysis
            }
        };
        if hint.problems.iter().any(|problem| {
            problem.kind == kind
                && problem.line == diagnostic.line
                && problem.column == diagnostic.column
                && problem.message == diagnostic.message
        }) {
            continue;
        }
        hint.problems
            .push(crate::features::learning::LearningProblem {
                kind,
                severity,
                line: diagnostic.line,
                column: diagnostic.column,
                text: crate::features::learning::LearningProblemText::InterpreterDiagnostic,
                message: diagnostic.message.clone(),
                suggestion: None,
            });
    }
}

impl CurrentLearningAnalysis {
    pub(super) fn accepts(self, result: LearningAnalysisIdentity) -> bool {
        self.generation == result.generation
            && self.active_document_id == Some(result.document_id)
            && self.learning_document_id == Some(result.document_id)
            && self.revision == result.revision
            && self.line == result.line
            && self.language == Some(result.language)
    }
}

#[cfg(test)]
mod identity_tests {
    use super::*;

    #[test]
    fn cursor_changes_keep_preparation_current_until_the_source_changes() {
        let worker = LearningAnalysisWorker {
            state: Arc::new((
                Mutex::new(LearningAnalysisWorkerState::default()),
                Condvar::new(),
            )),
            generation: Arc::new(AtomicU64::new(0)),
        };
        let source = LearningSourceIdentity {
            document_id: 2,
            revision: 9,
            language: Language::Potigol,
        };
        worker.invalidate(1, Some(source));
        worker.invalidate(2, Some(source));
        assert_ne!(worker.generation.load(Ordering::Acquire), 1);
        assert!(worker.state.0.lock().unwrap().is_current_source(source));

        worker.invalidate(
            3,
            Some(LearningSourceIdentity {
                revision: 10,
                ..source
            }),
        );
        assert!(!worker.state.0.lock().unwrap().is_current_source(source));
        worker.invalidate(4, None);
        assert!(!worker.state.0.lock().unwrap().is_current_source(source));
    }

    #[test]
    fn invalidating_learning_releases_queued_sources_and_rejects_old_requests() {
        let worker = LearningAnalysisWorker {
            state: Arc::new((
                Mutex::new(LearningAnalysisWorkerState::default()),
                Condvar::new(),
            )),
            generation: Arc::new(AtomicU64::new(0)),
        };
        let source = LearningSourceIdentity {
            document_id: 2,
            revision: 9,
            language: Language::Potigol,
        };
        let contents = Arc::new("escreva 1".to_owned());
        let weak = Arc::downgrade(&contents);
        worker.invalidate(1, Some(source));
        worker.submit(LearningAnalysisRequest {
            generation: 1,
            document_id: source.document_id,
            revision: source.revision,
            line: 1,
            contents,
            language: source.language,
            runtime_diagnostics: None,
            editor_diagnostics: None,
        });
        assert!(weak.upgrade().is_some());
        worker.invalidate(2, None);
        assert!(weak.upgrade().is_none());
        worker.submit(LearningAnalysisRequest {
            generation: 1,
            document_id: source.document_id,
            revision: source.revision,
            line: 1,
            contents: Arc::new("escreva 2".to_owned()),
            language: source.language,
            runtime_diagnostics: None,
            editor_diagnostics: None,
        });
        let state = worker.state.0.lock().unwrap();
        assert!(state.latest_request.is_none());
        assert!(state.retained_source.is_none());
    }

    #[test]
    fn rejects_obsolete_learning_results_after_edits_switches_and_close() {
        let result = LearningAnalysisIdentity {
            generation: 5,
            document_id: 2,
            revision: 9,
            line: 4,
            language: Language::Portugol,
        };
        let current = CurrentLearningAnalysis {
            generation: 5,
            active_document_id: Some(2),
            learning_document_id: Some(2),
            revision: 9,
            line: 4,
            language: Some(Language::Portugol),
        };
        assert!(current.accepts(result));
        for changed in [
            CurrentLearningAnalysis {
                generation: 6,
                ..current
            },
            CurrentLearningAnalysis {
                revision: 10,
                ..current
            },
            CurrentLearningAnalysis {
                active_document_id: Some(3),
                ..current
            },
            CurrentLearningAnalysis {
                learning_document_id: None,
                ..current
            },
            CurrentLearningAnalysis { line: 5, ..current },
            CurrentLearningAnalysis {
                language: Some(Language::Visualg),
                ..current
            },
        ] {
            assert!(!changed.accepts(result));
        }
        let mut generation = 5;
        let mut hint = None;
        for _ in 0..1000 {
            invalidate_learning_hint(&mut generation, &mut hint);
        }
        assert_eq!(generation, 1005);
        assert!(
            !CurrentLearningAnalysis {
                generation,
                ..current
            }
            .accepts(result)
        );
    }
}

pub(super) fn invalidate_learning_hint(
    generation: &mut u64,
    hint: &mut Option<LearningHint>,
) -> u64 {
    *generation = generation.wrapping_add(1).max(1);
    *hint = None;
    *generation
}

pub(super) fn project_scan_is_current(
    current_project_generation: u64,
    current_scan_generation: u64,
    current_root: Option<&Path>,
    project_generation: u64,
    scan_generation: u64,
    root: &Path,
    loading_project: bool,
) -> bool {
    current_project_generation == project_generation
        && current_scan_generation == scan_generation
        && (loading_project || current_root == Some(root))
}

#[derive(Default)]
pub(super) struct LearningAnalysisWorkerState {
    latest_request: Option<LearningAnalysisRequest>,
    retained_source: Option<LearningSourceIdentity>,
    shutdown: bool,
}

impl LearningAnalysisWorkerState {
    fn is_current_source(&self, source: LearningSourceIdentity) -> bool {
        !self.shutdown && self.retained_source == Some(source)
    }
}

pub(super) struct LearningAnalysisWorker {
    state: Arc<(Mutex<LearningAnalysisWorkerState>, Condvar)>,
    generation: Arc<AtomicU64>,
}

impl LearningAnalysisWorker {
    pub(super) fn new(sender: ComponentSender<MainWindow>) -> Self {
        let state = Arc::new((
            Mutex::new(LearningAnalysisWorkerState::default()),
            Condvar::new(),
        ));
        let generation = Arc::new(AtomicU64::new(0));
        let state_for_worker = Arc::clone(&state);
        let generation_for_worker = Arc::clone(&generation);
        std::thread::spawn(move || {
            use crate::language_api::PreparedLearning;
            let mut prepared: Option<(
                Arc<String>,
                LearningSourceIdentity,
                Box<dyn PreparedLearning>,
            )> = None;
            loop {
                let request = {
                    let (state_lock, wake) = &*state_for_worker;
                    let mut state = state_lock
                        .lock()
                        .unwrap_or_else(std::sync::PoisonError::into_inner);
                    while state.latest_request.is_none() && !state.shutdown {
                        if prepared
                            .as_ref()
                            .is_some_and(|(_, source, _)| state.retained_source != Some(*source))
                        {
                            // Dropping a large program must not hold the submission lock.
                            drop(state);
                            prepared = None;
                            state = state_lock
                                .lock()
                                .unwrap_or_else(std::sync::PoisonError::into_inner);
                            continue;
                        }
                        if prepared.is_some() {
                            let (next, timeout) = wake
                                .wait_timeout(state, std::time::Duration::from_secs(2))
                                .unwrap_or_else(std::sync::PoisonError::into_inner);
                            state = next;
                            if timeout.timed_out() {
                                drop(state);
                                prepared = None;
                                state = state_lock
                                    .lock()
                                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                            }
                        } else {
                            state = wake
                                .wait(state)
                                .unwrap_or_else(std::sync::PoisonError::into_inner);
                        }
                    }
                    if state.shutdown {
                        return;
                    }
                    state.latest_request.take().expect("request was checked")
                };
                if generation_for_worker.load(Ordering::Acquire) != request.generation {
                    continue;
                }

                let request_generation = request.generation;
                let source_identity = request.source_identity();
                if prepared.as_ref().is_some_and(|(source, identity, _)| {
                    *identity != source_identity || !Arc::ptr_eq(source, &request.contents)
                }) {
                    prepared = None;
                }
                let cancelled =
                    || generation_for_worker.load(Ordering::Acquire) != request_generation;
                // Cursor moves invalidate the hint, but the same parsed source remains useful.
                let source_cancelled = || {
                    let state = state_for_worker
                        .0
                        .lock()
                        .unwrap_or_else(std::sync::PoisonError::into_inner);
                    !state.is_current_source(source_identity)
                };
                let factory =
                    crate::languages::integration::for_language(request.language).prepare_learning;
                let mut adapter = |source: &str, line: usize, is_cancelled: &dyn Fn() -> bool| {
                    if prepared.is_none() {
                        let program = factory.expect("prepared adapter is registered")(
                            source,
                            &source_cancelled,
                        );
                        if source_cancelled() {
                            return crate::language_api::SourceLineAnalysisOutcome::Cancelled;
                        }
                        prepared = Some((Arc::clone(&request.contents), source_identity, program));
                    }
                    if is_cancelled() {
                        return crate::language_api::SourceLineAnalysisOutcome::Cancelled;
                    }
                    prepared
                        .as_ref()
                        .expect("program was prepared")
                        .2
                        .analyze(source, line)
                };
                let adapter = factory.map(|_| {
                    &mut adapter
                        as &mut dyn FnMut(
                            &str,
                            usize,
                            &dyn Fn() -> bool,
                        )
                            -> crate::language_api::SourceLineAnalysisOutcome
                });
                let hint = learning_hint_with_adapter(
                    &request.contents,
                    request.line,
                    request.language,
                    request.runtime_diagnostics.as_deref().unwrap_or_default(),
                    cancelled,
                    adapter,
                )
                .map(|mut hint| {
                    merge_editor_diagnostics(
                        &mut hint,
                        request.editor_diagnostics.as_deref().unwrap_or_default(),
                    );
                    hint
                });
                if let Some(hint) = hint
                    && generation_for_worker.load(Ordering::Acquire) == request_generation
                {
                    sender.input(MainWindowMsg::LearningAnalysisReady {
                        generation: request.generation,
                        document_id: request.document_id,
                        revision: request.revision,
                        line: request.line,
                        language: request.language,
                        hint,
                    });
                }
            }
        });
        Self { state, generation }
    }

    fn invalidate(&self, generation: u64, source: Option<LearningSourceIdentity>) {
        self.generation.store(generation, Ordering::Release);
        let (state_lock, wake) = &*self.state;
        let mut state = state_lock
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        state.latest_request = None;
        state.retained_source = source;
        wake.notify_one();
    }

    pub(super) fn submit(&self, request: LearningAnalysisRequest) {
        if self.generation.load(Ordering::Acquire) != request.generation {
            return;
        }
        let (state_lock, wake) = &*self.state;
        let mut state = state_lock
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if state.shutdown || self.generation.load(Ordering::Acquire) != request.generation {
            return;
        }
        state.latest_request = Some(request);
        wake.notify_one();
    }
}

impl Drop for LearningAnalysisWorker {
    fn drop(&mut self) {
        self.generation.fetch_add(1, Ordering::AcqRel);
        let (state_lock, wake) = &*self.state;
        let mut state = state_lock
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        state.shutdown = true;
        state.latest_request = None;
        wake.notify_one();
    }
}

#[derive(Default)]
pub(super) struct DiagnosticsAnalysisWorkerState {
    latest_request: Option<DiagnosticsAnalysisRequest>,
    shutdown: bool,
}

pub(super) struct DiagnosticsAnalysisWorker {
    state: Arc<(Mutex<DiagnosticsAnalysisWorkerState>, Condvar)>,
    generation: Arc<AtomicU64>,
}

impl DiagnosticsAnalysisWorker {
    pub(super) fn new(sender: ComponentSender<MainWindow>) -> Self {
        let state = Arc::new((
            Mutex::new(DiagnosticsAnalysisWorkerState::default()),
            Condvar::new(),
        ));
        let generation = Arc::new(AtomicU64::new(0));
        let state_for_worker = Arc::clone(&state);
        let generation_for_worker = Arc::clone(&generation);
        std::thread::spawn(move || {
            loop {
                let request = {
                    let (state_lock, wake) = &*state_for_worker;
                    let mut state = state_lock
                        .lock()
                        .unwrap_or_else(std::sync::PoisonError::into_inner);
                    while state.latest_request.is_none() && !state.shutdown {
                        state = wake
                            .wait(state)
                            .unwrap_or_else(std::sync::PoisonError::into_inner);
                    }
                    if state.shutdown {
                        return;
                    }
                    state.latest_request.take().expect("request was checked")
                };
                if generation_for_worker.load(Ordering::Acquire) != request.identity.generation {
                    continue;
                }

                let diagnostics = diagnostics::analyze_cancellable(
                    request.identity.document_id,
                    &request.source_name,
                    request.source_path.as_deref(),
                    request.identity.language,
                    &request.contents,
                    || generation_for_worker.load(Ordering::Acquire) != request.identity.generation,
                );
                if let Some(diagnostics) = diagnostics
                    && generation_for_worker.load(Ordering::Acquire) == request.identity.generation
                {
                    sender.input(MainWindowMsg::DiagnosticsAnalysisReady {
                        identity: request.identity,
                        diagnostics,
                    });
                }
            }
        });
        Self { state, generation }
    }

    pub(super) fn invalidate(&self, generation: u64) {
        self.generation.store(generation, Ordering::Release);
        let (state_lock, _) = &*self.state;
        let mut state = state_lock
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        state.latest_request = None;
    }

    pub(super) fn submit(&self, request: DiagnosticsAnalysisRequest) {
        if self.generation.load(Ordering::Acquire) != request.identity.generation {
            return;
        }
        let (state_lock, wake) = &*self.state;
        let mut state = state_lock
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if state.shutdown || self.generation.load(Ordering::Acquire) != request.identity.generation
        {
            return;
        }
        state.latest_request = Some(request);
        wake.notify_one();
    }
}

impl Drop for DiagnosticsAnalysisWorker {
    fn drop(&mut self) {
        self.generation.fetch_add(1, Ordering::AcqRel);
        let (state_lock, wake) = &*self.state;
        let mut state = state_lock
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        state.shutdown = true;
        state.latest_request = None;
        wake.notify_one();
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct DiagnosticNavigation {
    pub(super) serial: u64,
    pub(super) document_id: u64,
    pub(super) offset: usize,
}

#[derive(Default)]
pub(super) struct DebounceTimer {
    source: Rc<RefCell<Option<gtk::glib::SourceId>>>,
}

impl DebounceTimer {
    pub(super) fn schedule(&self, delay: Duration, callback: impl FnOnce() + 'static) {
        self.cancel();
        let source_for_callback = self.source.clone();
        let source = gtk::glib::timeout_add_local_once(delay, move || {
            source_for_callback.borrow_mut().take();
            callback();
        });
        *self.source.borrow_mut() = Some(source);
    }

    pub(super) fn cancel(&self) {
        if let Some(source) = self.source.borrow_mut().take() {
            source.remove();
        }
    }
}

impl Drop for DebounceTimer {
    fn drop(&mut self) {
        self.cancel();
    }
}

impl MainWindow {
    pub(super) fn release_prepared_learning(&mut self) {
        self.learning_debounce.cancel();
        self.learning_generation = self.learning_generation.wrapping_add(1).max(1);
        self.learning_worker
            .invalidate(self.learning_generation, None);
        self.learning_loading = false;
    }

    pub(super) fn schedule_learning_refresh(
        &mut self,
        sender: ComponentSender<Self>,
        delay: Duration,
    ) {
        let generation =
            invalidate_learning_hint(&mut self.learning_generation, &mut self.learning_hint);
        let source = self
            .active_document()
            .map(|document| LearningSourceIdentity {
                document_id: document.id,
                revision: self.learning_revision,
                language: document.language,
            });
        self.learning_worker.invalidate(generation, source);
        self.learning_document_id = self.active_document_id;
        self.learning_language = self.active_document().map(|document| document.language);
        self.learning_loading = self.learning_document_id.is_some();
        if self.learning_document_id.is_some() {
            self.learning_debounce.schedule(delay, move || {
                sender.input(MainWindowMsg::LearningDebounceElapsed(generation));
            });
        } else {
            self.learning_debounce.cancel();
        }
    }

    pub(super) fn schedule_diagnostics_refresh(
        &mut self,
        sender: ComponentSender<Self>,
        delay: Duration,
    ) {
        self.diagnostics_generation = self.diagnostics_generation.wrapping_add(1).max(1);
        let generation = self.diagnostics_generation;
        self.diagnostics_worker.invalidate(generation);
        self.diagnostics_pending = None;
        let Some(document) = self.active_document() else {
            self.diagnostics_debounce.cancel();
            return;
        };
        let identity = AnalysisIdentity {
            generation,
            document_id: document.id,
            revision: document.revision,
            language: document.language,
        };
        self.diagnostics_pending = Some(identity);
        self.diagnostics_debounce.schedule(delay, move || {
            sender.input(MainWindowMsg::DiagnosticsDebounceElapsed(identity));
        });
    }

    pub(super) fn shared_analysis_contents(
        &mut self,
        document_id: u64,
        revision: u64,
    ) -> Option<Arc<String>> {
        if let Some((cached_document_id, cached_revision, contents)) =
            &self.analysis_source_snapshot
            && *cached_document_id == document_id
            && *cached_revision == revision
        {
            return Some(Arc::clone(contents));
        }

        let document = self
            .documents
            .iter()
            .find(|document| document.id == document_id)?;
        let contents = Arc::clone(&document.contents);
        self.analysis_source_snapshot = Some((document_id, revision, Arc::clone(&contents)));
        Some(contents)
    }

    pub(super) fn ensure_diagnostics_for_active_document(&mut self, sender: ComponentSender<Self>) {
        if self.diagnostics_active_document_id != self.active_document_id {
            self.diagnostics_active_document_id = self.active_document_id;
            self.diagnostics_generation = self.diagnostics_generation.wrapping_add(1).max(1);
            self.diagnostics_debounce.cancel();
            self.diagnostics_worker
                .invalidate(self.diagnostics_generation);
            self.diagnostics_pending = None;
        }
        let should_analyze = self
            .active_document()
            .is_some_and(|document| document.diagnostics.is_none());
        if should_analyze
            && !self.diagnostics_pending.is_some_and(|identity| {
                Some(identity.document_id) == self.active_document_id
                    && self.active_document().is_some_and(|document| {
                        identity.revision == document.revision
                            && identity.language == document.language
                    })
            })
        {
            self.schedule_diagnostics_refresh(sender, Duration::from_millis(40));
        }
    }

    pub(super) fn all_diagnostics(&self) -> Vec<EditorDiagnostic> {
        let mut diagnostics = Vec::new();
        for document in &self.documents {
            let static_diagnostics = document.diagnostics.as_deref().unwrap_or_default();
            diagnostics.extend(static_diagnostics.iter().cloned());
            diagnostics.extend(
                document
                    .runtime_diagnostics
                    .iter()
                    .filter(|runtime| {
                        !static_diagnostics.iter().any(|static_diagnostic| {
                            static_diagnostic.category == runtime.category
                                && static_diagnostic.message == runtime.message
                                && static_diagnostic.line == runtime.line
                                && static_diagnostic.column == runtime.column
                        })
                    })
                    .cloned(),
            );
        }
        diagnostics
    }
}

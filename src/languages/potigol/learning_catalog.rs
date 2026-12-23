use crate::features::learning::catalog::LibraryCallKnowledge;
use crate::languages::model::SourceCall;

pub(crate) fn is_jerimum_call_candidate(call: &SourceCall) -> bool {
    lookup_jerimum_call_candidate(call).is_some()
}

pub(crate) fn lookup_library_call(call: &SourceCall) -> Option<LibraryCallKnowledge> {
    if !call
        .library
        .as_deref()
        .is_some_and(|library| library.eq_ignore_ascii_case("jerimum"))
    {
        return None;
    }
    lookup_jerimum_call_candidate(call)
}

fn lookup_jerimum_call_candidate(call: &SourceCall) -> Option<LibraryCallKnowledge> {
    let receiver = call
        .receiver
        .as_deref()
        .unwrap_or_default()
        .to_ascii_lowercase();
    let knowledge = match (receiver.as_str(), call.member.as_str()) {
        ("jogo", "iniciar") => LibraryCallKnowledge {
            explanation: "m-3ff861e54dc6a5ae",
            concept: "m-45587a293b7c395a",
            experiment: "m-375f30d4406fba3d",
        },
        ("desenho", "incluir") => LibraryCallKnowledge {
            explanation: "m-0bde136ea4df3158",
            concept: "m-96e9017296e926b0",
            experiment: "m-6971cc0190baa303",
        },
        (_, "setColor") => LibraryCallKnowledge {
            explanation: "m-619da4720e529a64",
            concept: "m-d450cd1d894295b8",
            experiment: "m-ccb515d3b5bff430",
        },
        (_, "fillRect") => LibraryCallKnowledge {
            explanation: "m-69603ad01a4835f3",
            concept: "m-2567dcb609b72df6",
            experiment: "m-06e0b15a044c4757",
        },
        (_, "drawString") => LibraryCallKnowledge {
            explanation: "m-b64b5872bbdb1e60",
            concept: "m-6b90dd26813af3d4",
            experiment: "m-e72a0710411a108c",
        },
        _ => return None,
    };
    Some(knowledge)
}

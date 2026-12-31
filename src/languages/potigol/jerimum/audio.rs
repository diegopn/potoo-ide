use crate::features::media::audio::{AudioCommand, AudioResponse, conversion};
use crate::language_api::HostValue;
use potoo_potigol_interpreter::JerimumValue;

fn to_host(value: &JerimumValue) -> HostValue {
    match value {
        JerimumValue::Null => HostValue::Null,
        JerimumValue::Integer(value) => HostValue::Integer(*value),
        JerimumValue::Real(value) => HostValue::Real(*value),
        JerimumValue::Logical(value) => HostValue::Logical(*value),
        JerimumValue::String(value) => HostValue::String(value.clone()),
        JerimumValue::Array(values) => HostValue::Array(values.iter().map(to_host).collect()),
    }
}

pub(crate) fn command(function: &str, arguments: &[JerimumValue]) -> Result<AudioCommand, String> {
    let values: Vec<_> = arguments.iter().map(to_host).collect();
    conversion::command(function, &values)
}

pub(crate) fn response(response: AudioResponse) -> JerimumValue {
    match conversion::response(response) {
        HostValue::Null => JerimumValue::Null,
        HostValue::Integer(value) => JerimumValue::Integer(value),
        HostValue::Logical(value) => JerimumValue::Logical(value),
        _ => unreachable!("audio responses contain only null, integer or logical values"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn load_aliases_keep_their_cache_policies() {
        let arguments = [JerimumValue::String("tone.mp3".to_owned())];
        assert_eq!(
            command("carregar_som", &arguments),
            Ok(AudioCommand::Load {
                path: "tone.mp3".to_owned(),
                cache_by_path: true,
            })
        );
        assert_eq!(
            command("carregar_musica", &arguments),
            Ok(AudioCommand::Load {
                path: "tone.mp3".to_owned(),
                cache_by_path: false,
            })
        );
    }

    #[test]
    fn playback_functions_map_to_typed_commands() {
        let cases = [
            (
                "reproduzir_som",
                vec![JerimumValue::Integer(4), JerimumValue::Logical(true)],
                AudioCommand::Play {
                    handle: 4,
                    repeat: true,
                },
            ),
            (
                "definir_posicao_atual_musica",
                vec![JerimumValue::Integer(4), JerimumValue::Integer(250)],
                AudioCommand::Seek {
                    handle: 4,
                    milliseconds: 250,
                },
            ),
            (
                "definir_volume_reproducao",
                vec![JerimumValue::Integer(4), JerimumValue::Integer(65)],
                AudioCommand::SetPlaybackVolume {
                    handle: 4,
                    percent: 65,
                },
            ),
        ];

        for (function, arguments, expected) in cases {
            assert_eq!(command(function, &arguments), Ok(expected));
        }
    }

    #[test]
    fn invalid_calls_keep_their_errors_and_replies_keep_their_value_types() {
        assert_eq!(
            command("pausar_som", &[]),
            Err("argumento 1 deve ser inteiro".to_owned())
        );
        assert_eq!(
            command("audio_desconhecido", &[]),
            Err("função de áudio desconhecida: audio_desconhecido".to_owned())
        );
        assert!(matches!(response(AudioResponse::Unit), JerimumValue::Null));
        assert!(matches!(
            response(AudioResponse::Handle(4)),
            JerimumValue::Integer(4)
        ));
        assert!(matches!(
            response(AudioResponse::Logical(true)),
            JerimumValue::Logical(true)
        ));
    }
}

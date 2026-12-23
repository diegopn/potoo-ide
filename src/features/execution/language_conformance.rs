use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::fs;
use std::path::PathBuf;
use std::time::Duration;

use super::{ControlAction, ExecutionDiagnostic, ExecutionEvent, InputPrompt, start};
use crate::features::robot::{RobotFacing, RobotWorld};
use crate::languages::model::Language;
use potoo_ap_csp_pseudocode_interpreter as ap_csp;
use potoo_sl_interpreter as sl;

fn run_through_ide(source: &str, language: Language, inputs: &[&str]) -> String {
    let program = start(source.to_owned(), language, None, None, false);
    let mut output = String::new();
    let mut next_input = inputs.iter();
    loop {
        match program
            .events
            .recv_timeout(Duration::from_secs(2))
            .expect("execution event should arrive")
        {
            ExecutionEvent::Output(text) => output.push_str(&text),
            ExecutionEvent::ReplaceOutput(text) => output.clone_from(&text),
            ExecutionEvent::ClearOutput => output.clear(),
            ExecutionEvent::InputRequested(_) => program
                .input
                .send(next_input.next().copied().unwrap_or_default().to_owned())
                .unwrap(),
            ExecutionEvent::InputPromptCancelled | ExecutionEvent::SystemBeep => {}
            ExecutionEvent::FileSelectionRequested { .. } => {
                program.input.send(String::new()).unwrap()
            }
            ExecutionEvent::HostRequest { response, .. } => {
                let _ = response.send(Err("unsupported in conformance host".to_owned()));
            }
            ExecutionEvent::AudioRequest { response, .. } => {
                let _ = response.send(Err("unsupported in conformance host".to_owned()));
            }
            ExecutionEvent::Debugger(_) => program.control.send(ControlAction::Continue).unwrap(),
            ExecutionEvent::RobotWorldChanged(_) => {}
            ExecutionEvent::LineChanged(_) => {}
            ExecutionEvent::Finished { result, .. } => {
                result.expect("program should finish successfully");
                break;
            }
        }
    }
    output
}

#[test]
fn new_pseudolanguage_starters_run_through_the_ide() {
    let cases: [(Language, &[&str], &str); 4] = [
        (Language::Glossa, &["2", "8", "12"], "Μέσος όρος: 10"),
        (Language::Cambridge, &["8", "6", "-1"], "Média: 7"),
        (Language::AlgoBox, &["5"], "15"),
        (Language::Lse, &["8", "12", "6", "-1"], "Moyenne : 7"),
    ];
    for (language, inputs, expected) in cases {
        let output = run_through_ide(language.sample(), language, inputs);
        assert!(output.contains(expected), "{language:?}: {output:?}");
    }
}

struct TestProject(PathBuf);

#[test]
fn new_pseudolanguage_files_stay_within_the_project() {
    let project = TestProject::new("new-pseudolanguage-files");
    let cambridge = r#"OPENFILE "notes.txt" FOR WRITE
WRITEFILE "notes.txt", "hello"
CLOSEFILE "notes.txt"
OPENFILE "notes.txt" FOR READ
DECLARE line : STRING
READFILE "notes.txt", line
CLOSEFILE "notes.txt"
OUTPUT line
"#;
    let (output, _, _, _, _, result) = run_language_with_project(
        cambridge,
        Language::Cambridge,
        Some(project.0.clone()),
        &[],
        true,
    );
    result.expect("Cambridge text files should work");
    assert_eq!(output.trim(), "hello");

    let lse = "10 X <- 42\n20 GARER X, 1, 'records.dat', S\n30 CHARGER Y, 1, 'records.dat', S\n40 AFFICHER Y\n50 TERMINER";
    let (output, _, _, _, _, result) =
        run_language_with_project(lse, Language::Lse, Some(project.0.clone()), &[], true);
    result.expect("LSE records should work");
    assert!(output.contains("42"));

    for (language, source) in [
        (Language::Cambridge, "OPENFILE \"../outside.txt\" FOR WRITE"),
        (
            Language::Lse,
            "10 X <- 42\n20 GARER X, 1, '../outside.dat', S",
        ),
    ] {
        let (_, _, _, _, _, result) =
            run_language_with_project(source, language, Some(project.0.clone()), &[], true);
        assert!(
            result.is_err(),
            "{language:?} should reject paths outside the project"
        );
    }
}

impl TestProject {
    fn new(label: &str) -> Self {
        let path = std::env::temp_dir().join(format!("potoo-ide-{label}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).expect("temporary project should be created");
        Self(path)
    }
}

impl Drop for TestProject {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn run_ide_with_project(
    source: &str,
    project_root: Option<PathBuf>,
    inputs: &[&str],
    send_empty_when_missing: bool,
) -> (
    String,
    Vec<String>,
    Vec<InputPrompt>,
    bool,
    bool,
    Result<(), Vec<ExecutionDiagnostic>>,
) {
    run_language_with_project(
        source,
        Language::Sl,
        project_root,
        inputs,
        send_empty_when_missing,
    )
}

fn run_language_with_project(
    source: &str,
    language: Language,
    project_root: Option<PathBuf>,
    inputs: &[&str],
    send_empty_when_missing: bool,
) -> (
    String,
    Vec<String>,
    Vec<InputPrompt>,
    bool,
    bool,
    Result<(), Vec<ExecutionDiagnostic>>,
) {
    let program = start(source.to_owned(), language, None, project_root, false);
    let mut output = String::new();
    let mut output_snapshots = Vec::new();
    let mut prompts = Vec::new();
    let mut next_input = inputs.iter();
    let mut system_beep = false;
    let mut input_cancelled = false;
    loop {
        match program
            .events
            .recv_timeout(Duration::from_secs(2))
            .expect("SL execution event should arrive")
        {
            ExecutionEvent::Output(text) => output.push_str(&text),
            ExecutionEvent::ReplaceOutput(text) => {
                output = text;
                output_snapshots.push(output.clone());
            }
            ExecutionEvent::ClearOutput => {
                output.clear();
                output_snapshots.push(String::new());
            }
            ExecutionEvent::InputRequested(prompt) => {
                prompts.push(prompt);
                if let Some(input) = next_input.next() {
                    program.input.send((*input).to_owned()).unwrap();
                } else if send_empty_when_missing {
                    program.input.send(String::new()).unwrap();
                }
            }
            ExecutionEvent::InputPromptCancelled => input_cancelled = true,
            ExecutionEvent::SystemBeep => system_beep = true,
            ExecutionEvent::FileSelectionRequested { .. } => {
                program.input.send(String::new()).unwrap()
            }
            ExecutionEvent::HostRequest { response, .. } => {
                let _ = response.send(Err("unsupported in SL integration test".to_owned()));
            }
            ExecutionEvent::AudioRequest { response, .. } => {
                let _ = response.send(Err("unsupported in SL integration test".to_owned()));
            }
            ExecutionEvent::Debugger(_) => program.control.send(ControlAction::Continue).unwrap(),
            ExecutionEvent::RobotWorldChanged(_) | ExecutionEvent::LineChanged(_) => {}
            ExecutionEvent::Finished { result, .. } => {
                return (
                    output,
                    output_snapshots,
                    prompts,
                    system_beep,
                    input_cancelled,
                    result,
                );
            }
        }
    }
}

#[test]
fn calango_library_functions_and_clear_screen_run_through_the_ide_adapter() {
    let source = r#"algoritmo conformance;
principal
escreval("conteúdo temporário");
limpaTela();
escreval(pi());
escreval(abs(-2));
escreval(absoluto(-3));
escreval(exp(2, 3));
escreval(raizQuadrada(81));
escreval(aleatorio(5));
escreval(asciiCaracter(65));
escreval(caracterAscii('B'));
escreval(caracterTexto("abc", 1));
escreval(convCaractTexto(convTextoCaract("Olá")));
escreval(comparaTexto("a", "b"));
escreval(copia("abcdef", 1, 3));
escreval(maiusculo("ábc"));
escreval(minusculo("ABC"));
escreval(maiusculoCaracter('z'));
escreval(minusculoCaracter('A'));
escreval(tamanhoTexto("ação"));
fimPrincipal
"#;

    let output = run_through_ide(source, Language::Calango, &[]);
    let values = output.lines().collect::<Vec<_>>();

    assert!(!output.contains("conteúdo temporário"), "{output:?}");
    let pi = values[0].parse::<f64>().expect("pi should be numeric");
    assert!((pi - std::f64::consts::PI).abs() < 1e-6);
    assert_eq!(&values[1..5], &["2", "3", "8", "9"]);
    assert!(
        values[5]
            .parse::<i64>()
            .is_ok_and(|value| (0..5).contains(&value))
    );
    assert_eq!(
        &values[6..],
        &[
            "A", "66", "b", "Olá", "-1", "bcd", "ÁBC", "abc", "Z", "a", "4"
        ]
    );
}

#[test]
fn visualg_every_numeric_and_text_builtin_runs_through_the_ide_adapter() {
    let source = r#"algoritmo "conformance"
inicio
  escreval(Abs(-2), ArcCos(1), ArcSen(0), ArcTan(0), Cos(0), CoTan(Pi / 4))
  escreval(Exp(2.0, 3.0), GrauPrad(180), Int(-1.8), Log(100), LogN(1), Pi)
  escreval(Quad(3), RadpGrau(Pi), RaizQ(9), Sen(0), Tan(0))
  escreval(Rand(), RandI(10))
  escreval(Asc("B"), Carac(65), Caracpnum("42"), Caracpnum("2.5"))
  escreval(Compr("abc"), Copia("abcdef", 2, 3), Maiusc("abc"), Minusc("ABC"))
  escreval(Numpcarac(7), Pos("cd", "abcd"), Pos("xy", "abcd"))
fimalgoritmo
"#;

    let output = run_through_ide(source, Language::Visualg, &[]);
    let lines = output
        .lines()
        .map(|line| line.split_whitespace().collect::<Vec<_>>())
        .collect::<Vec<_>>();

    assert_eq!(lines[0][0], "2");
    assert!((lines[0][1].parse::<f64>().unwrap()).abs() < 1e-12);
    assert!((lines[0][2].parse::<f64>().unwrap()).abs() < 1e-12);
    assert!((lines[0][3].parse::<f64>().unwrap()).abs() < 1e-12);
    assert!((lines[0][4].parse::<f64>().unwrap() - 1.0).abs() < 1e-12);
    assert!((lines[0][5].parse::<f64>().unwrap() - 1.00000065).abs() < 1e-6);
    assert!((lines[1][0].parse::<f64>().unwrap() - 8.0).abs() < 1e-12);
    assert!((lines[1][1].parse::<f64>().unwrap() - std::f64::consts::PI).abs() < 1e-12);
    assert_eq!(lines[1][2], "-1");
    assert!((lines[1][3].parse::<f64>().unwrap() - 2.0).abs() < 1e-12);
    assert!((lines[1][4].parse::<f64>().unwrap()).abs() < 1e-12);
    assert!((lines[1][5].parse::<f64>().unwrap() - 3.141592).abs() < 1e-12);
    assert_eq!(lines[2][0], "9");
    assert!((lines[2][1].parse::<f64>().unwrap() - 179.99996).abs() < 1e-5);
    assert_eq!(&lines[2][2..], &["3", "0", "0"]);
    let random = lines[3][0].parse::<f64>().unwrap();
    let random_integer = lines[3][1].parse::<i64>().unwrap();
    assert!((0.0..1.0).contains(&random));
    assert!((0..10).contains(&random_integer));
    assert_eq!(
        &lines[4..],
        &[
            vec!["66A", "42", "2.5"],
            vec!["3bcdABCabc"],
            vec!["7", "3", "0"],
        ]
    );
}

#[test]
fn gportugol_input_output_and_every_math_builtin_run_through_the_ide_adapter() {
    let source = r#"algoritmo conformance;
variáveis valor: real; fim-variáveis
início
  valor := leia();
  imprima(absoluto(valor), "|", arredonda(2.5), "|", potencia(2.0, 3.0), "|", raiz_quadrada(81.0));
fim
"#;

    assert_eq!(
        run_through_ide(source, Language::GPortugol, &["-3.5"]),
        "3.50|3.50|8.00|9.00\n"
    );
}

#[test]
fn potigol_builtin_aliases_and_input_helpers_run_through_the_ide_adapter() {
    let source = r#"escreva [abs(-2), sqrt(9), sen(0), cos(0), tan(0), tg(0), arcsen(0), arccos(1), arctg(0), log(1), log10(100), raiz(16), raiz(27, 3)]
escreva [min(3, 2), menor(3, 2), max(3, 2), maior(3, 2)]
escreva Lista(2, 7)
escreva lista(2, 9)
escreva BigInt("12345678901234567890")
escreva bigint("12345678901234567891")
escreva aleatório() >= 0.0 e aleatório() < 1.0
escreva aleatorio() >= 0.0 e aleatorio() < 1.0
escreva aleatório(10) >= 1 e aleatório(10) <= 10
escreva aleatorio(10) >= 1 e aleatorio(10) <= 10
escreva aleatório([2, 4, 6])
escreva aleatorio([2, 4, 6])
inteiros = leia_inteiros(2)
reais = leia_reais(2)
numeros = leia_numeros(2)
números = leia_números(2)
textos = leia_textos(",")
escreva inteiros
escreva reais
escreva numeros
escreva números
escreva textos
espera(0)
escreva "fim"
"#;
    let inputs = ["1 2", "1.5 2.5", "3.5 4.5", "5.5 6.5", "um,dois"];

    let output = run_through_ide(source, Language::Potigol, &inputs);
    let lines = output.lines().collect::<Vec<_>>();

    assert_eq!(
        lines[0],
        "[2.0, 3.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 2.0, 4.0, 3.0]"
    );
    assert_eq!(lines[1], "[2, 2, 3, 3]");
    assert_eq!(lines[2], "[7, 7]");
    assert_eq!(lines[3], "[9, 9]");
    assert_eq!(lines[4], "12345678901234567890");
    assert_eq!(lines[5], "12345678901234567891");
    assert_eq!(&lines[6..10], &["verdadeiro"; 4]);
    for value in &lines[10..12] {
        assert!(
            value
                .parse::<i64>()
                .is_ok_and(|number| [2, 4, 6].contains(&number)),
            "random list value should be an element of the source list, got {value:?}"
        );
    }
    assert_eq!(
        &lines[12..],
        &[
            "[1, 2]",
            "[1.5, 2.5]",
            "[3.5, 4.5]",
            "[5.5, 6.5]",
            "[um, dois]",
            "fim"
        ]
    );
}

#[test]
fn mapler_statement_expression_and_primitive_type_productions_run_through_the_ide_adapter() {
    let source = r#"variaveis
    inteiro: inteiro;
    decimal: real;
    ativo: logico;
    texto: cadeia;
    letra: caractere;
    valores: vetor [1..2] de inteiro;
    i: inteiro;
    verificar: modulo;
inicio
    inteiro <- -2;
    decimal <- 2.5 + 0.5;
    ativo <- verdadeiro e nao falso ou falso;
    texto <- "mapler";
    ler letra;
    valores[1] <- 3;
    valores[2] <- 4;
    escrever inteiro;
    escrever decimal;
    escrever ativo;
    escrever texto;
    escrever letra;
    escrever valores[1] + valores[2];
    escrever 9 - 4;
    escrever 2 * 3;
    escrever 8 / 2;
    escrever 1 = 1;
    escrever 1 < 2;
    escrever 1 <= 1;
    escrever 2 > 1;
    escrever 2 >= 2;
    se ativo entao
        escrever "if";
    senao
        escrever "else";
    fim se;
    i <- 0;
    enquanto i < 1 faca
        i <- i + 1;
    fim enquanto;
    repita
        i <- i + 1;
    ate (i < 2);
    para i de 1 ate 2 passo 1 faca
        escrever i;
    fim para;
    verificar;
fim.

modulo verificar;
    se inteiro = -2 entao
        escrever "module";
    senao
        escrever "module error";
    fim se;
fim modulo;
"#;

    let output = run_through_ide(source, Language::Mapler, &["M"]);

    assert_eq!(
        output.lines().collect::<Vec<_>>(),
        [
            "-2",
            "3",
            "verdadeiro",
            "mapler",
            "M",
            "7",
            "5",
            "6",
            "4",
            "verdadeiro",
            "verdadeiro",
            "verdadeiro",
            "verdadeiro",
            "verdadeiro",
            "if",
            "1",
            "2",
            "module"
        ]
    );
}

#[test]
fn pseint_builtin_names_and_accented_aliases_run_through_the_ide_adapter() {
    let source = r#"Algoritmo FuncionesPseInt
    Escribir PI, ":", EULER, ":", RC(9), ":", RAIZ(9), ":", ABS(-2)
    Escribir LN(1), ":", EXP(0), ":", SEN(0), ":", ASEN(0), ":", COS(0), ":", ACOS(1), ":", TAN(0), ":", ATAN(0)
    Escribir TRUNC(-1.8), ":", REDON(2.5), ":", LONGITUD("niño"), ":", CONVERTIRANUMERO("12.5"), ":", CONVERTIRANÚMERO("13.5")
    Escribir CONVERTIRATEXTO(1.25), ":", SUBCADENA("abcdef", 2, 4)
    Escribir MAYUSCULAS("ábc"), ":", MAYÚSCULAS("niño"), ":", MINUSCULAS("ÁBC"), ":", MINÚSCULAS("NIÑO")
    Escribir CONCATENAR("ola", "mundo")
    Escribir AZAR(10), ":", ALEATORIO(2, 4)
FinAlgoritmo
"#;

    let output = run_through_ide(source, Language::PseInt, &[]);
    let lines = output.lines().collect::<Vec<_>>();

    assert!(lines[0].starts_with("3.1415926536:2.7182818285:3:3:2"));
    assert_eq!(lines[1], "0:1:0:0:1:0:0:0");
    assert_eq!(lines[2], "-1:3:4:12.5:13.5");
    assert_eq!(lines[3], "1.25:bcd");
    assert_eq!(lines[4], "ÁBC:NIÑO:ábc:niño");
    assert_eq!(lines[5], "olamundo");
    let (random, inclusive) = lines[6]
        .split_once(':')
        .expect("random built-ins should produce two values");
    assert!(
        random
            .parse::<i64>()
            .is_ok_and(|value| (0..10).contains(&value))
    );
    assert!(
        inclusive
            .parse::<i64>()
            .is_ok_and(|value| (2..=4).contains(&value))
    );
}

#[derive(Default)]
struct ConformanceRobot {
    can_move_calls: Cell<usize>,
    can_move_directions: RefCell<Vec<ap_csp::Direction>>,
    forward_calls: usize,
    left_calls: usize,
    right_calls: usize,
    move_blocked: bool,
}

impl ap_csp::RobotGrid for ConformanceRobot {
    fn can_move(&self, direction: ap_csp::Direction) -> bool {
        self.can_move_calls.set(self.can_move_calls.get() + 1);
        self.can_move_directions.borrow_mut().push(direction);
        true
    }

    fn move_forward(&mut self) -> bool {
        self.forward_calls += 1;
        !self.move_blocked
    }

    fn rotate_left(&mut self) {
        self.left_calls += 1;
    }

    fn rotate_right(&mut self) {
        self.right_calls += 1;
    }
}

#[test]
fn ap_csp_blocked_robot_move_terminates_the_remaining_program() {
    let source = "DISPLAY(1)\nMOVE_FORWARD()\nDISPLAY(2)";
    let program = ap_csp::parse(source).expect("blocked-move source should parse");
    let checked = ap_csp::check(program).expect("blocked-move source should typecheck");
    let host = ApCspConformanceHost {
        robot: ConformanceRobot {
            move_blocked: true,
            ..ConformanceRobot::default()
        },
        ..ApCspConformanceHost::default()
    };
    let mut interpreter = ap_csp::Interpreter::new(host);

    let execution = interpreter
        .run(&checked)
        .expect("a blocked robot move should terminate normally");

    assert!(execution.terminated_by_robot);
    assert_eq!(interpreter.host().output, [ap_csp::Value::Number(1.0)]);
    assert_eq!(interpreter.host().robot.forward_calls, 1);
}
#[test]
fn ap_csp_list_input_and_random_builtins_run_through_the_ide_adapter() {
    let source = r#"PROCEDURE twice(value) {
  RETURN(value * 2)
}
numbers ← [1, 3]
APPEND(numbers, 5)
INSERT(numbers, 2, 2)
REMOVE(numbers, 1)
numbers[1] ← 7
DISPLAY(LENGTH(numbers))
DISPLAY(numbers[1])
DISPLAY(twice(INPUT()))
DISPLAY(RANDOM(3, 7))
"#;

    let output = run_through_ide(source, Language::ApCsp, &["6"]);
    let values = output.split_whitespace().collect::<Vec<_>>();

    assert_eq!(&values[..3], &["3", "7", "12"]);
    assert!(
        values[3]
            .parse::<i64>()
            .is_ok_and(|value| (3..=7).contains(&value)),
        "AP CSP random value should be in the inclusive requested range, got {:?}",
        values[3]
    );
}

#[test]
fn sl_statement_expression_target_and_type_productions_execute_through_the_interpreter() {
    let source = r#"programa grammar
tipos
Ponto: registro
{
x: numerico
z: numerico
}
var
p: Ponto
matrix: matriz [2,2] numerico
opened: vector [*] numerico
fixed: vector [3] numerico
i: numerico
total: numerico
inputValue: numerico
flag: logico
name: cadena
const
limit = 2
inicio
p = {3, 4}
p.x = p.x + 1
matrix[1,1] = 2
matrix[1][2] = 3
dim(opened, 2)
opened[1] = 1
opened[2] = 2
fixed = {1, 2, 3}
name = "grammar"
flag = (not false) and ((-1 < +2) and (2 <= 2) and (3 > 2) and (3 >= 3) and (1 != 2)) or false
si flag {
total = matrix[1][2] + p.x
}
sino {
total = 99
}
eval {
caso total = 7
total = total + 1
caso false
total = 99
sino
total = 99
}
i = 0
mientras i < 1 {
i = i + 1
}
repetir
i = i + 1
hasta (i >= 2)
desde i = 1 hasta limit paso 1 {
total = total + i
}
leer(inputValue)
total = total + inputValue
imprimir(name, p.x, matrix[1][2], opened[2], fixed[3], -inputValue, +inputValue, 2 ^ 3, 8 % 3, total)
imprimir(dobro(total))
incrementar(total)
imprimir(total)
imprimir(ifval(false, "no", "yes"), ifval(true, "yes", "no"))
fin
subrutina dobro(value: numerico) retorna numerico
inicio
retorna value * 2
fin
subrutina incrementar(ref value: numerico)
inicio
value = value + 1
retorna
fin
"#;
    let program = sl::parse(source).expect("all SL grammar productions should parse");
    let host = SlConformanceHost {
        input: ["3".to_owned()].into(),
        ..SlConformanceHost::default()
    };
    let mut interpreter = sl::Interpreter::new(host);

    interpreter
        .run(&program)
        .expect("all SL statement and expression productions should run");

    assert_eq!(
        interpreter.host().output,
        "grammar§4§3§2§3§-3§3§8§2§14§28§15§yes§yes§"
    );
}

#[derive(Default)]
struct ApCspConformanceHost {
    input: VecDeque<ap_csp::Value>,
    output: Vec<ap_csp::Value>,
    random_calls: usize,
    robot: ConformanceRobot,
}

impl ap_csp::Host for ApCspConformanceHost {
    fn input(&mut self) -> Result<ap_csp::Value, String> {
        self.input
            .pop_front()
            .ok_or_else(|| "unexpected conformance input".to_owned())
    }

    fn display(&mut self, value: &ap_csp::Value) -> Result<(), String> {
        self.output.push(value.clone());
        Ok(())
    }

    fn random_integer(&mut self, _lower: i64, upper: i64) -> Result<i64, String> {
        self.random_calls += 1;
        Ok(upper)
    }

    fn robot(&mut self) -> Option<&mut dyn ap_csp::RobotGrid> {
        Some(&mut self.robot)
    }
}

#[test]
fn ap_csp_statements_expressions_lists_and_procedures_run_with_all_builtin_calls() {
    let source = r#"PROCEDURE twice(value) {
  RETURN(value * 2)
}
numbers ← [1, 3]
APPEND(numbers, 5)
INSERT(numbers, 2, 2)
REMOVE(numbers, 1)
numbers[1] ← 7
result ← twice(21)
DISPLAY(LENGTH(numbers))
DISPLAY(numbers[1])
DISPLAY(result)
DISPLAY(INPUT())
DISPLAY(RANDOM(3, 7))
negative ← -1
DISPLAY(negative)
counter ← 0
REPEAT 2 TIMES {
  counter ← counter + 1
}
REPEAT UNTIL (counter = 4) {
  counter ← counter + 1
}
FOR EACH item IN numbers {
  counter ← counter + item
}
IF (NOT FALSE AND counter >= 14) {
  DISPLAY(TRUE)
} ELSE {
  DISPLAY(FALSE)
}
DISPLAY(9 - 4 = 5 AND 2 * 3 = 6 AND 8 / 2 = 4 AND 7 MOD 4 = 3)
DISPLAY(1 != 2 AND 1 < 2 AND 2 <= 2 AND 3 > 2 AND 3 >= 3)
DISPLAY(CAN_MOVE("forward"))
DISPLAY(CAN_MOVE("backward"))
DISPLAY(CAN_MOVE("left"))
DISPLAY(CAN_MOVE("right"))
MOVE_FORWARD()
ROTATE_LEFT()
ROTATE_RIGHT()
"#;
    let program = ap_csp::parse(source).expect("every AP CSP grammar construct should parse");
    let checked = ap_csp::check(program).expect("the AP CSP conformance program should typecheck");
    let host = ApCspConformanceHost {
        input: [ap_csp::Value::Number(6.0)].into(),
        ..ApCspConformanceHost::default()
    };
    let mut interpreter = ap_csp::Interpreter::new(host);

    interpreter
        .run(&checked)
        .expect("all AP CSP library operations should execute");

    let host = interpreter.host();
    assert_eq!(
        host.output,
        [
            ap_csp::Value::Number(3.0),
            ap_csp::Value::Number(7.0),
            ap_csp::Value::Number(42.0),
            ap_csp::Value::Number(6.0),
            ap_csp::Value::Number(7.0),
            ap_csp::Value::Number(-1.0),
            ap_csp::Value::Boolean(true),
            ap_csp::Value::Boolean(true),
            ap_csp::Value::Boolean(true),
            ap_csp::Value::Boolean(true),
            ap_csp::Value::Boolean(true),
            ap_csp::Value::Boolean(true),
            ap_csp::Value::Boolean(true),
        ]
    );
    assert_eq!(host.random_calls, 1);
    assert_eq!(host.robot.can_move_calls.get(), 4);
    assert_eq!(
        host.robot.can_move_directions.borrow().as_slice(),
        [
            ap_csp::Direction::Forward,
            ap_csp::Direction::Backward,
            ap_csp::Direction::Left,
            ap_csp::Direction::Right,
        ]
    );
    assert_eq!(host.robot.forward_calls, 1);
    assert_eq!(host.robot.left_calls, 1);
    assert_eq!(host.robot.right_calls, 1);
}

#[test]
fn ap_csp_robot_updates_are_coalesced_during_fast_execution() {
    let source = (0..512)
        .map(|_| "ROTATE_RIGHT()")
        .collect::<Vec<_>>()
        .join("\n");
    let program = start(source, Language::ApCsp, None, None, false);
    let mut world_updates = 0;
    let mut final_world = RobotWorld::default();

    loop {
        match program
            .events
            .recv_timeout(Duration::from_secs(2))
            .expect("AP CSP execution should produce events")
        {
            ExecutionEvent::RobotWorldChanged(world) => {
                world_updates += 1;
                final_world = world;
            }
            ExecutionEvent::Finished { result, .. } => {
                result.expect("the robot program should finish");
                break;
            }
            ExecutionEvent::InputRequested(_) => program.input.send(String::new()).unwrap(),
            ExecutionEvent::Debugger(_) => program.control.send(ControlAction::Continue).unwrap(),
            ExecutionEvent::Output(_)
            | ExecutionEvent::ReplaceOutput(_)
            | ExecutionEvent::ClearOutput
            | ExecutionEvent::InputPromptCancelled
            | ExecutionEvent::FileSelectionRequested { .. }
            | ExecutionEvent::HostRequest { .. }
            | ExecutionEvent::AudioRequest { .. }
            | ExecutionEvent::SystemBeep
            | ExecutionEvent::LineChanged(_) => {}
        }
    }

    assert!(
        world_updates < 256,
        "fast robot commands should produce bounded UI updates, got {world_updates}"
    );
    assert_eq!(final_world.facing(), RobotFacing::North);
    assert_eq!((final_world.row(), final_world.column()), (4, 0));
}

#[test]
fn sl_sequential_output_uses_batched_append_events() {
    let statements = (0..256)
        .map(|_| "imprimir(\"x\")")
        .collect::<Vec<_>>()
        .join("\n");
    let source = format!("programa saida\ninicio\n{statements}\nfin");
    let program = start(source, Language::Sl, None, None, false);
    let mut append_events = 0;
    let mut replace_events = 0;
    let mut output = String::new();

    loop {
        match program
            .events
            .recv_timeout(Duration::from_secs(2))
            .expect("SL output execution should produce events")
        {
            ExecutionEvent::Output(text) => {
                append_events += 1;
                output.push_str(&text);
            }
            ExecutionEvent::ReplaceOutput(text) => {
                replace_events += 1;
                output = text;
            }
            ExecutionEvent::Finished { result, .. } => {
                result.expect("the SL output program should finish");
                break;
            }
            ExecutionEvent::InputRequested(_) => program.input.send(String::new()).unwrap(),
            ExecutionEvent::Debugger(_) => program.control.send(ControlAction::Continue).unwrap(),
            ExecutionEvent::ClearOutput
            | ExecutionEvent::InputPromptCancelled
            | ExecutionEvent::FileSelectionRequested { .. }
            | ExecutionEvent::HostRequest { .. }
            | ExecutionEvent::AudioRequest { .. }
            | ExecutionEvent::SystemBeep
            | ExecutionEvent::RobotWorldChanged(_)
            | ExecutionEvent::LineChanged(_) => {}
        }
    }

    assert!(!output.is_empty(), "the program should keep its output");
    assert_eq!(
        replace_events, 0,
        "sequential output should not redraw the complete SL screen"
    );
    assert!(
        append_events < 8,
        "sequential output should be batched, got {append_events} append events"
    );
}

#[test]
fn sl_cursor_output_coalesces_screen_replacements() {
    let statements = (0..256)
        .map(|_| "imprimir(\"x\")")
        .collect::<Vec<_>>()
        .join("\n");
    let source = format!("programa tela\ninicio\nset_curpos(1, 1)\n{statements}\nfin");
    let program = start(source, Language::Sl, None, None, false);
    let mut replace_events = 0;
    let mut output = String::new();

    loop {
        match program
            .events
            .recv_timeout(Duration::from_secs(2))
            .expect("SL screen execution should produce events")
        {
            ExecutionEvent::ReplaceOutput(text) => {
                replace_events += 1;
                output = text;
            }
            ExecutionEvent::Output(text) => output.push_str(&text),
            ExecutionEvent::Finished { result, .. } => {
                result.expect("the SL screen program should finish");
                break;
            }
            ExecutionEvent::InputRequested(_) => program.input.send(String::new()).unwrap(),
            ExecutionEvent::Debugger(_) => program.control.send(ControlAction::Continue).unwrap(),
            ExecutionEvent::ClearOutput
            | ExecutionEvent::InputPromptCancelled
            | ExecutionEvent::FileSelectionRequested { .. }
            | ExecutionEvent::HostRequest { .. }
            | ExecutionEvent::AudioRequest { .. }
            | ExecutionEvent::SystemBeep
            | ExecutionEvent::RobotWorldChanged(_)
            | ExecutionEvent::LineChanged(_) => {}
        }
    }

    assert!(
        replace_events < 16,
        "fast SL screen writes should produce bounded snapshots, got {replace_events}"
    );
    assert_eq!(output.matches('x').count(), 256);
}

#[test]
fn sl_pending_screen_update_is_visible_before_input() {
    let source = r#"programa entrada
var
nome: cadena
inicio
set_curpos(1, 1)
imprimir("Nome: ")
leer(nome)
imprimir(nome)
fin"#;
    let program = start(source.to_owned(), Language::Sl, None, None, false);
    let mut prompt_was_visible = false;

    loop {
        match program
            .events
            .recv_timeout(Duration::from_secs(2))
            .expect("SL input execution should produce events")
        {
            ExecutionEvent::ReplaceOutput(text) => {
                prompt_was_visible |= text.contains("Nome:");
            }
            ExecutionEvent::InputRequested(_) => {
                assert!(
                    prompt_was_visible,
                    "screen output should be visible before the input prompt"
                );
                program.input.send("Potoo".to_owned()).unwrap();
            }
            ExecutionEvent::Finished { result, .. } => {
                result.expect("the SL input program should finish");
                break;
            }
            ExecutionEvent::Output(_)
            | ExecutionEvent::ClearOutput
            | ExecutionEvent::InputPromptCancelled
            | ExecutionEvent::FileSelectionRequested { .. }
            | ExecutionEvent::HostRequest { .. }
            | ExecutionEvent::AudioRequest { .. }
            | ExecutionEvent::SystemBeep
            | ExecutionEvent::RobotWorldChanged(_)
            | ExecutionEvent::LineChanged(_)
            | ExecutionEvent::Debugger(_) => {}
        }
    }

    assert!(prompt_was_visible);
}

#[test]
fn sl_pending_screen_update_is_visible_before_debug_pause() {
    let source = r#"programa depuracao
inicio
set_curpos(1, 1)
imprimir("Etapa 1")
imprimir("Etapa 2")
fin"#;
    let program = start(source.to_owned(), Language::Sl, None, None, true);
    let mut first_step_was_visible = false;
    let mut screen_was_visible_at_debug_pause = false;

    loop {
        match program
            .events
            .recv_timeout(Duration::from_secs(2))
            .expect("SL debug execution should produce events")
        {
            ExecutionEvent::ReplaceOutput(text) => {
                first_step_was_visible |= text.contains("Etapa 1");
            }
            ExecutionEvent::Debugger(_) => {
                if first_step_was_visible {
                    screen_was_visible_at_debug_pause = true;
                }
                program.control.send(ControlAction::Step).unwrap();
            }
            ExecutionEvent::Finished { result, .. } => {
                result.expect("the SL debug program should finish");
                break;
            }
            ExecutionEvent::InputRequested(_) => program.input.send(String::new()).unwrap(),
            ExecutionEvent::Output(_)
            | ExecutionEvent::ClearOutput
            | ExecutionEvent::InputPromptCancelled
            | ExecutionEvent::FileSelectionRequested { .. }
            | ExecutionEvent::HostRequest { .. }
            | ExecutionEvent::AudioRequest { .. }
            | ExecutionEvent::SystemBeep
            | ExecutionEvent::RobotWorldChanged(_)
            | ExecutionEvent::LineChanged(_) => {}
        }
    }

    assert!(
        screen_was_visible_at_debug_pause,
        "screen output should be visible before a single-step pause"
    );
}

#[test]
fn ap_csp_robot_program_runs_and_reports_its_world_to_the_ide() {
    let source = r#"DISPLAY(CAN_MOVE("forward"))
MOVE_FORWARD()
ROTATE_RIGHT()
MOVE_FORWARD()
MOVE_FORWARD()
DISPLAY(CAN_MOVE("forward"))
ROTATE_LEFT()
DISPLAY(CAN_MOVE("forward"))
MOVE_FORWARD()
DISPLAY(CAN_MOVE("forward"))"#;
    let program = start(source.to_owned(), Language::ApCsp, None, None, false);
    let mut output = String::new();
    let mut world = RobotWorld::default();

    loop {
        match program
            .events
            .recv_timeout(Duration::from_secs(2))
            .expect("AP CSP execution should finish")
        {
            ExecutionEvent::Finished { result, .. } => {
                result.expect("robot program should execute through the IDE adapter");
                break;
            }
            ExecutionEvent::InputRequested(_) => program.input.send(String::new()).unwrap(),
            ExecutionEvent::FileSelectionRequested { .. }
            | ExecutionEvent::HostRequest { .. }
            | ExecutionEvent::AudioRequest { .. }
            | ExecutionEvent::SystemBeep
            | ExecutionEvent::InputPromptCancelled
            | ExecutionEvent::Debugger(_)
            | ExecutionEvent::LineChanged(_)
            | ExecutionEvent::ClearOutput => {
                panic!("unexpected event in AP CSP robot integration test")
            }
            ExecutionEvent::Output(text) => output.push_str(&text),
            ExecutionEvent::ReplaceOutput(text) => output.clone_from(&text),
            ExecutionEvent::RobotWorldChanged(updated) => world = updated,
        }
    }

    assert_eq!(
        output.split_whitespace().collect::<Vec<_>>(),
        ["true", "false", "true", "false"]
    );
    assert_eq!((world.row(), world.column()), (2, 2));
    assert_eq!(world.facing(), RobotFacing::North);
}

#[test]
fn ap_csp_robot_example_reaches_the_goal() {
    let source = crate::languages::ap_csp::examples::SAMPLE;
    let program = start(source.to_owned(), Language::ApCsp, None, None, false);
    let mut world = RobotWorld::default();
    let mut output = String::new();
    let mut choices = [
        "9", "2", "1", "3", "3", "1", "1", "1", "1", "2", "1", "1", "1", "1",
    ]
    .into_iter();
    loop {
        match program
            .events
            .recv_timeout(Duration::from_secs(5))
            .expect("robot example should finish")
        {
            ExecutionEvent::RobotWorldChanged(updated) => world = updated,
            ExecutionEvent::Output(text) => output.push_str(&text),
            ExecutionEvent::ReplaceOutput(text) => output = text,
            ExecutionEvent::Finished { result, .. } => {
                result.expect("robot example should run");
                break;
            }
            ExecutionEvent::InputRequested(_) => program
                .input
                .send(choices.next().expect("unexpected input request").to_owned())
                .unwrap(),
            _ => {}
        }
    }
    assert_eq!((world.row(), world.column()), (0, 4));
    assert!(output.contains("Caminho bloqueado!"), "{output}");
    assert!(output.contains("Opção inválida."), "{output}");
    assert!(output.contains("Você venceu!"), "{output}");
    assert!(choices.next().is_none());
}

#[test]
fn ap_csp_robot_world_tracks_each_debug_step() {
    let source = "MOVE_FORWARD()\nROTATE_RIGHT()\nMOVE_FORWARD()";
    let program = start(source.to_owned(), Language::ApCsp, None, None, true);
    let mut worlds = Vec::new();
    let mut debug_steps = 0;
    loop {
        match program
            .events
            .recv_timeout(Duration::from_secs(2))
            .expect("debug execution should produce events")
        {
            ExecutionEvent::Debugger(_) => {
                debug_steps += 1;
                program.control.send(ControlAction::Step).unwrap();
            }
            ExecutionEvent::RobotWorldChanged(world) => worlds.push(world),
            ExecutionEvent::Finished { result, .. } => {
                result.expect("AP CSP debug run should finish");
                break;
            }
            ExecutionEvent::InputRequested(_) => program.input.send(String::new()).unwrap(),
            ExecutionEvent::Output(_)
            | ExecutionEvent::ReplaceOutput(_)
            | ExecutionEvent::ClearOutput
            | ExecutionEvent::InputPromptCancelled
            | ExecutionEvent::FileSelectionRequested { .. }
            | ExecutionEvent::HostRequest { .. }
            | ExecutionEvent::AudioRequest { .. }
            | ExecutionEvent::SystemBeep
            | ExecutionEvent::LineChanged(_) => {}
        }
    }

    assert_eq!(debug_steps, 3);
    assert_eq!(worlds.len(), 3);
    assert_eq!((worlds[0].row(), worlds[0].column()), (3, 0));
    assert_eq!((worlds[1].row(), worlds[1].column()), (3, 0));
    assert_eq!(worlds[1].facing(), RobotFacing::East);
    assert_eq!((worlds[2].row(), worlds[2].column()), (3, 1));
}

#[test]
fn sl_console_services_render_in_the_existing_output_and_clear_it() {
    let source = r#"programa console
var
row: numerico
column: numerico
rows: numerico
columns: numerico
foreground: numerico
background: numerico
inicio
imprimir("A")
set_curpos(2, 4)
imprimir("B")
get_curpos(row, column)
imprimir(row)
imprimir(column)
get_scrsize(rows, columns)
imprimir(rows)
imprimir(columns)
set_color(3, 4)
get_color(foreground, background)
imprimir(foreground)
imprimir(background)
beep(440, 0)
cls()
imprimir("Tela limpa")
fin"#;

    let (output, snapshots, _, system_beep, _, result) =
        run_ide_with_project(source, None, &[], true);

    result.expect("SL console services should run in the IDE");
    assert!(
        snapshots
            .iter()
            .any(|screen| screen.contains('A') && screen.contains('B'))
    );
    assert!(
        snapshots
            .iter()
            .any(|screen| screen.contains("25") && screen.contains("80"))
    );
    assert!(
        snapshots.iter().any(String::is_empty),
        "cls should clear Saída"
    );
    assert!(output.contains("Tela limpa"));
    assert!(system_beep, "beep should request the desktop system sound");
}

#[test]
fn sl_standard_input_and_output_use_only_project_files() {
    let project = TestProject::new("sl-files");
    fs::write(project.0.join("entrada.txt"), "8\n6\n").expect("input fixture should be created");
    let source = r#"programa arquivos
var
nota: numerico
inicio
imprimir(set_stdin("entrada.txt"))
imprimir(eof())
leer(nota)
imprimir(nota)
leer(nota)
imprimir(nota)
imprimir(eof())
imprimir(set_stdin("ausente.txt"))
imprimir(set_stdout("saida.txt", "wt"))
imprimir("primeira")
imprimir(set_stdout("saida.txt", "at"))
imprimir("segunda")
imprimir(set_stdout(""))
imprimir("visível")
fin"#;

    let (output, _, _, _, _, result) =
        run_ide_with_project(source, Some(project.0.clone()), &[], true);

    result.expect("SL file input and output should run inside the project");
    let written = fs::read_to_string(project.0.join("saida.txt"))
        .expect("SL should create its redirected output file");
    assert!(written.contains("primeira"), "{written:?}");
    assert!(written.contains("segunda"), "{written:?}");
    assert!(output.contains("visível"), "{output:?}");
    assert!(!output.contains("primeira") && !output.contains("segunda"));
}

#[test]
fn sl_readkey_uses_character_input_and_timeout_clears_the_prompt() {
    let source = "programa teclado\nvar\nkey: numerico\ninicio\nkey = readkey()\nimprimir(key)\nbeep(440, 0)\nfin";
    let (output, _, prompts, system_beep, _, result) =
        run_ide_with_project(source, None, &["K"], false);

    result.expect("readkey should accept the existing program input field");
    assert!(output.contains("75"), "{output:?}");
    assert!(prompts.len() == 1 && prompts[0].immediate_character);
    assert!(system_beep);

    let (output, _, prompts, _, input_cancelled, result) = run_ide_with_project(
        "programa timeout\ninicio\nimprimir(readkey(1))\nfin",
        None,
        &[],
        false,
    );
    result.expect("timed-out readkey should return zero instead of failing");
    assert!(output.contains('0'), "{output:?}");
    assert_eq!(prompts.len(), 1);
    assert!(
        input_cancelled,
        "timed-out input prompt should be dismissed"
    );
}

#[derive(Default)]
struct SlConformanceHost {
    input: VecDeque<String>,
    output: String,
    parameters: Vec<String>,
    environment_calls: Vec<(String, Vec<sl::Value>)>,
}

impl sl::Host for SlConformanceHost {
    fn input(&mut self) -> Result<String, String> {
        self.input
            .pop_front()
            .ok_or_else(|| "unexpected SL conformance input".to_owned())
    }

    fn output(&mut self, text: &str) -> Result<(), String> {
        self.output.push_str(text);
        self.output.push('§');
        Ok(())
    }

    fn parameters(&self) -> Vec<String> {
        self.parameters.clone()
    }

    fn environment(
        &mut self,
        operation: &str,
        arguments: &[sl::Value],
    ) -> Result<sl::HostResponse, String> {
        self.environment_calls
            .push((operation.to_owned(), arguments.to_vec()));
        let response = match operation {
            "eof" => Some(sl::Value::Boolean(false)),
            "get_color" => {
                return Ok(sl::HostResponse {
                    value: None,
                    out_parameters: vec![(0, sl::Value::Number(7.0)), (1, sl::Value::Number(0.0))],
                });
            }
            "get_curpos" => {
                return Ok(sl::HostResponse {
                    value: None,
                    out_parameters: vec![(0, sl::Value::Number(4.0)), (1, sl::Value::Number(9.0))],
                });
            }
            "get_scrsize" => {
                return Ok(sl::HostResponse {
                    value: None,
                    out_parameters: vec![
                        (0, sl::Value::Number(24.0)),
                        (1, sl::Value::Number(80.0)),
                    ],
                });
            }
            "readkey" | "runcmd" => Some(sl::Value::Number(65.0)),
            "set_stdin" | "set_stdout" => Some(sl::Value::Boolean(true)),
            "beep" | "cls" | "set_color" | "set_curpos" | "terminar" => None,
            other => return Err(format!("unexpected SL host operation `{other}`")),
        };
        Ok(sl::HostResponse {
            value: response,
            out_parameters: Vec::new(),
        })
    }
}

#[test]
fn sl_standard_functions_and_environment_calls_run_with_a_complete_host() {
    let source = r#"programa conformance
var
value: numerico
other: numerico
first: numerico
second: numerico
row: numerico
column: numerico
height: numerico
width: numerico
values: vector [2] numerico
inicio
imprimir(abs(-2))
imprimir(arctan(1))
imprimir(cos(0))
imprimir(exp(1))
imprimir(int(-1.8))
imprimir(log(100))
imprimir(sin(0))
imprimir(sqrt(9))
imprimir(tan(0))
imprimir(ascii(65))
imprimir(lower("ABC"))
imprimir(ord("A"))
imprimir(pos("café", "é"))
imprimir(strdup("ha", 3))
imprimir(strlen("açã"))
imprimir(substr("açã🙂", 2, 2))
imprimir(upper("ábc"))
imprimir(str(12.5))
imprimir(str(12.5, 6))
imprimir(str(12.5, 6, 1))
imprimir(str(12.5, 6, 1, "0"))
imprimir(val("23.5"))
values[1] = 2
values[2] = 5
imprimir(alen(values))
imprimir(ifval(true, "yes", "no"))
value = 3
first = 5
second = 9
imprimir(inc(value))
imprimir(dec(value, 2))
swap(first, second)
imprimir(first)
intercambiar(first, second)
imprimir(first)
imprimir(second)
imprimir(max(4, 7))
imprimir(min(4, 7))
imprimir(random(10, 7))
imprimir(pcount())
imprimir(paramval(1))
imprimir(sec() > 0)
imprimir(get_ifs())
set_ifs("|")
imprimir(get_ifs())
leer(value, other)
imprimir(value)
imprimir(other)
imprimir(get_ofs())
set_ofs("|!")
imprimir(get_ofs())
imprimir(eof())
beep(440, 20)
cls()
get_color(first, second)
get_curpos(row, column)
get_scrsize(height, width)
imprimir(first)
imprimir(second)
imprimir(row)
imprimir(column)
imprimir(height)
imprimir(width)
imprimir(readkey())
set_color(7, 0)
set_curpos(1, 1)
imprimir(set_stdin("keyboard"))
leer(value, other)
imprimir(value)
imprimir(other)
imprimir(set_stdout("output.txt", "wt"))
imprimir(runcmd("true"))
leer(value)
imprimir(value)
terminar("done")
fin
"#;
    let program = sl::parse(source).expect("SL conformance program should parse");
    let host = SlConformanceHost {
        input: ["17|18".to_owned(), "19,20".to_owned(), "21".to_owned()].into(),
        parameters: vec!["argument-1".to_owned(), "argument-2".to_owned()],
        ..SlConformanceHost::default()
    };
    let mut interpreter = sl::Interpreter::new(host);

    interpreter
        .run(&program)
        .expect("each SL standard function should execute with its required host");

    let host = interpreter.host();
    let expected_host_operations = [
        "eof",
        "beep",
        "cls",
        "get_color",
        "get_curpos",
        "get_scrsize",
        "readkey",
        "set_color",
        "set_curpos",
        "set_stdin",
        "set_stdout",
        "runcmd",
        "terminar",
    ];
    assert_eq!(
        host.environment_calls
            .iter()
            .map(|(operation, _)| operation.as_str())
            .collect::<Vec<_>>(),
        expected_host_operations
    );
    let values = host.output.split_terminator('§').collect::<Vec<_>>();
    assert_eq!(values.len(), 55, "SL built-in outputs: {:?}", values);
    assert_eq!(
        &values[..31],
        &[
            "2",
            "0.7853981633974483",
            "1",
            "2.718281828459045",
            "-1",
            "2",
            "0",
            "3",
            "0",
            "A",
            "abc",
            "65",
            "4",
            "hahaha",
            "3",
            "çã",
            "ÁBC",
            "12.50",
            " 12.50",
            "  12.5",
            "0012.5",
            "23.5",
            "2",
            "yes",
            "4",
            "2",
            "9",
            "5",
            "9",
            "7",
            "4",
        ]
    );
    assert!(
        values[31]
            .parse::<i64>()
            .is_ok_and(|value| (0..10).contains(&value)),
        "SL random result should be bounded, got {:?}",
        values[31]
    );
    assert_eq!(
        &values[32..],
        &[
            "2",
            "argument-1",
            "TRUE",
            ",",
            "|",
            "17",
            "18",
            ",<nodim>",
            "|!",
            "FALSE",
            "7",
            "0",
            "4",
            "9",
            "24",
            "80",
            "65",
            "TRUE",
            "19",
            "20",
            "TRUE",
            "65",
            "21",
        ]
    );
}

#[test]
fn sl_runcmd_reports_that_external_commands_are_not_available_in_the_ide() {
    let program = start(
        "programa terminal\ninicio\nruncmd(\"echo fora\")\nfin\n".to_owned(),
        Language::Sl,
        None,
        None,
        false,
    );
    loop {
        match program
            .events
            .recv_timeout(Duration::from_secs(2))
            .expect("SL terminal operation should finish")
        {
            ExecutionEvent::Finished { result, .. } => {
                let diagnostics = result.expect_err("external commands are disabled in the IDE");
                assert!(
                    diagnostics[0].message.contains("runcmd")
                        && diagnostics[0].message.contains("não está disponível"),
                    "{}",
                    diagnostics[0].message
                );
                break;
            }
            ExecutionEvent::InputRequested(_) => program.input.send(String::new()).unwrap(),
            ExecutionEvent::Debugger(_) => program.control.send(ControlAction::Continue).unwrap(),
            ExecutionEvent::FileSelectionRequested { .. }
            | ExecutionEvent::HostRequest { .. }
            | ExecutionEvent::AudioRequest { .. }
            | ExecutionEvent::SystemBeep
            | ExecutionEvent::RobotWorldChanged(_)
            | ExecutionEvent::InputPromptCancelled
            | ExecutionEvent::ReplaceOutput(_)
            | ExecutionEvent::LineChanged(_)
            | ExecutionEvent::Output(_)
            | ExecutionEvent::ClearOutput => {
                panic!("unexpected event in the SL host limitation check")
            }
        }
    }
}

#[test]
fn calango_arrays_procedures_and_typed_functions_run_through_the_ide_adapter() {
    let source = r#"algoritmo conformance;
funcao inteiro duplicar(inteiro valor)
retorna valor * 2;
fimFuncao
procedimento mostrar(inteiro valor)
escreval(valor);
fimProcedimento
principal
inteiro valores[2];
valores[0] = 3;
valores[1] = 4;
mostrar(duplicar(valores[0] + valores[1]));
fimPrincipal
"#;

    assert_eq!(run_through_ide(source, Language::Calango, &[]), "14\n");
}

#[test]
fn gportugol_vectors_matrices_and_functions_run_through_the_ide_adapter() {
    let source = r#"algoritmo conformance;
variáveis vetor: matriz[3] de inteiros; grade: matriz[2][2] de inteiros; fim-variáveis
início
  vetor[0] := 7;
  vetor[2] := 9;
  grade[1][0] := 4;
  grade[1][1] := 5;
  imprima(somar(vetor[0], grade[1][1]));
  imprima(vetor[2], "|", grade[1][0] + grade[1][1]);
fim
função somar(a: inteiro, b: inteiro): inteiro
início retorne a + b; fim
"#;

    assert_eq!(
        run_through_ide(source, Language::GPortugol, &[]),
        "12\n9|9\n"
    );
}

#[test]
fn portugol_studio_vectors_matrices_and_functions_run_through_the_ide_adapter() {
    let source = r#"programa {
  funcao inteiro soma(inteiro a, inteiro b) {
    retorne a + b
  }
  funcao inicio() {
    inteiro valores[3]
    valores[0] = 4
    valores[1] = 5
    inteiro matriz[2][2]
    matriz[1][0] = 6
    escreva(soma(valores[0] + valores[1], matriz[1][0]))
  }
}"#;

    assert_eq!(
        run_through_ide(source, Language::Portugol, &[]).trim(),
        "15"
    );
}

#[test]
fn potigol_functions_and_collection_operations_run_through_the_ide_adapter() {
    let source = r#"soma(a, b: Inteiro): Inteiro = a + b
escreva soma(2, 3)
escreva [1, 2, 3].mapeie(x => x * 2)
escreva [1, 2, 3].selecione(x => x > 1)
escreva [1, 2, 3].reduza((x: Inteiro, y: Inteiro) => x + y)
"#;

    assert_eq!(
        run_through_ide(source, Language::Potigol, &[])
            .lines()
            .collect::<Vec<_>>(),
        ["5", "[2, 4, 6]", "[2, 3]", "6"]
    );
}

#[test]
fn pseint_arrays_subprograms_and_recursive_functions_run_through_the_ide_adapter() {
    let source = r#"SubProceso IncrementarArreglo(valores)
    valores[1] <- valores[1] + 1
FinSubProceso

Funcion resultado <- Factorial(numero)
    Si numero <= 1 Entonces
        resultado <- 1
    Sino
        resultado <- numero * Factorial(numero - 1)
    Fin Si
Fin Funcion

Algoritmo Conformance
    Dimension valores[1]
    valores[1] <- 1
    IncrementarArreglo(valores)
    Escribir valores[1], ":", Factorial(5)
FinAlgoritmo
"#;

    assert_eq!(run_through_ide(source, Language::PseInt, &[]), "2:120\n");
}

#[test]
fn visualg_vectors_procedures_and_functions_run_through_the_ide_adapter() {
    let source = r#"algoritmo "conformance"
var
  valores: vetor[1..2] de inteiro
procedimento alterar(var itens: vetor[1..2] de inteiro)
inicio
  itens[1] <- itens[1] + 1
fimprocedimento
funcao somar(a, b: inteiro): inteiro
inicio
  retorne a + b
fimfuncao
inicio
  valores[1] <- 3
  valores[2] <- 4
  alterar(valores)
  escreva(valores[1], "|", valores[2], "|", somar(valores[1], valores[2]))
fimalgoritmo
"#;

    assert_eq!(
        run_through_ide(source, Language::Visualg, &[]).trim(),
        "4| 4| 8"
    );
}

#[test]
fn glossa_runs_recursive_functions_arrays_procedures_and_control_flow() {
    let source = r#"ΠΡΟΓΡΑΜΜΑ Test
ΣΤΑΘΕΡΕΣ
N = 3
ΜΕΤΑΒΛΗΤΕΣ
ΑΚΕΡΑΙΕΣ: a[N], m[2, 2], i, total
ΑΡΧΗ
ΓΙΑ i ΑΠΟ 1 ΜΕΧΡΙ N ΕΠΑΝΑΛΑΒΕ
  a[i] <- fact(i)
ΤΕΛΟΣ_ΕΠΑΝΑΛΗΨΗΣ
m[1, 2] <- a[3]
total <- 0
ΚΑΛΕΣΕ add(a, total)
ΑΡΧΗ_ΕΠΑΝΑΛΗΨΗΣ
  total <- total + 1
ΜΕΧΡΙΣ_ΟΤΟΥ total >= 12
ΟΣΟ total < 14 ΕΠΑΝΑΛΑΒΕ
  total <- total + 1
ΤΕΛΟΣ_ΕΠΑΝΑΛΗΨΗΣ
ΕΠΙΛΕΞΕ total
ΠΕΡΙΠΤΩΣΗ ΑΠΟ 13 ΜΕΧΡΙ 15
  ΓΡΑΨΕ total, m[1, 2]
ΠΕΡΙΠΤΩΣΗ ΑΛΛΙΩΣ
  ΓΡΑΨΕ 0
ΤΕΛΟΣ_ΕΠΙΛΟΓΩΝ
ΤΕΛΟΣ_ΠΡΟΓΡΑΜΜΑΤΟΣ
ΣΥΝΑΡΤΗΣΗ fact(n): ΑΚΕΡΑΙΑ
ΜΕΤΑΒΛΗΤΕΣ
ΑΚΕΡΑΙΕΣ: n
ΑΡΧΗ
ΑΝ n <= 1 ΤΟΤΕ
  fact <- 1
ΑΛΛΙΩΣ
  fact <- n * fact(n - 1)
ΤΕΛΟΣ_ΑΝ
ΤΕΛΟΣ_ΣΥΝΑΡΤΗΣΗΣ
ΔΙΑΔΙΚΑΣΙΑ add(v, s)
ΜΕΤΑΒΛΗΤΕΣ
ΑΚΕΡΑΙΕΣ: v[3], s, j
ΑΡΧΗ
s <- 0
ΓΙΑ j ΑΠΟ 1 ΜΕΧΡΙ 3 ΕΠΑΝΑΛΑΒΕ
  s <- s + v[j]
ΤΕΛΟΣ_ΕΠΑΝΑΛΗΨΗΣ
ΤΕΛΟΣ_ΔΙΑΔΙΚΑΣΙΑΣ"#;
    let (output, _, _, _, _, result) =
        run_language_with_project(source, Language::Glossa, None, &[], true);
    result.expect("Glossa program should run through the IDE");
    assert_eq!(output.trim(), "14 6");
}

#[test]
fn glossa_runtime_errors_keep_the_interpreter_location() {
    for (declarations, statement, message) in [
        ("", "ΓΡΑΨΕ missing", "unknown variable or constant"),
        ("ΑΚΕΡΑΙΕΣ: x\n", "ΓΡΑΨΕ x", "uninitialized"),
        ("ΑΚΕΡΑΙΕΣ: a[2]\n", "ΓΡΑΨΕ a[0]", "outside"),
        ("", "ΓΡΑΨΕ 1 / 0", "division by zero"),
        ("ΑΚΕΡΑΙΕΣ: x\n", "x <- 'text'", "cannot be assigned"),
        ("", "ΚΑΛΕΣΕ missing(1)", "unknown procedure"),
    ] {
        let section = if declarations.is_empty() {
            String::new()
        } else {
            format!("ΜΕΤΑΒΛΗΤΕΣ\n{declarations}")
        };
        let source = format!("ΠΡΟΓΡΑΜΜΑ P\n{section}ΑΡΧΗ\n{statement}\nΤΕΛΟΣ_ΠΡΟΓΡΑΜΜΑΤΟΣ");
        let (_, _, _, _, _, result) =
            run_language_with_project(&source, Language::Glossa, None, &[], true);
        let errors = result.expect_err(statement);
        assert!(
            errors[0].message.contains(message),
            "{statement}: {errors:?}"
        );
        assert_eq!(
            errors[0].location.expect("expected diagnostic location").0,
            if declarations.is_empty() { 3 } else { 5 }
        );
    }
}

#[test]
fn glossa_can_stop_while_waiting_for_input() {
    let source = "ΠΡΟΓΡΑΜΜΑ P\nΜΕΤΑΒΛΗΤΕΣ\nΑΚΕΡΑΙΕΣ: x\nΑΡΧΗ\nΔΙΑΒΑΣΕ x\nΤΕΛΟΣ_ΠΡΟΓΡΑΜΜΑΤΟΣ";
    let program = start(source.to_owned(), Language::Glossa, None, None, false);
    assert!(matches!(
        program.events.recv_timeout(Duration::from_secs(2)).unwrap(),
        ExecutionEvent::InputRequested(_)
    ));
    program.control.send(ControlAction::Stop).unwrap();
    match program.events.recv_timeout(Duration::from_secs(2)).unwrap() {
        ExecutionEvent::Finished { stopped, .. } => assert!(stopped),
        event => panic!("unexpected event: {event:?}"),
    }
}

#[test]
fn glossa_math_functions_and_argument_errors() {
    let source = "ΠΡΟΓΡΑΜΜΑ P\nΑΡΧΗ\nΓΡΑΨΕ ΗΜ(0), ΣΥΝ(0), ΕΦ(0), Τ_Ρ(4), ΛΟΓ(1), Ε(0), Α_Μ(-2.8), Α_Τ(-3)\nΤΕΛΟΣ_ΠΡΟΓΡΑΜΜΑΤΟΣ";
    let (output, _, _, _, _, result) =
        run_language_with_project(source, Language::Glossa, None, &[], true);
    result.expect("mathematical functions should run");
    assert_eq!(output.trim(), "0 1 0 2 0 1 -2 3");

    let source = "ΠΡΟΓΡΑΜΜΑ P\nΑΡΧΗ\nΚΑΛΕΣΕ proc(1, 2)\nΤΕΛΟΣ_ΠΡΟΓΡΑΜΜΑΤΟΣ\nΔΙΑΔΙΚΑΣΙΑ proc(x)\nΜΕΤΑΒΛΗΤΕΣ\nΑΚΕΡΑΙΕΣ: x\nΑΡΧΗ\nΓΡΑΨΕ x\nΤΕΛΟΣ_ΔΙΑΔΙΚΑΣΙΑΣ";
    let (_, _, _, _, _, result) =
        run_language_with_project(source, Language::Glossa, None, &[], true);
    let errors = result.expect_err("incorrect argument count must be reported");
    assert!(
        errors[0]
            .message
            .contains("expects 1 argument(s), received 2")
    );
    assert_eq!(
        errors[0].location.expect("expected diagnostic location").0,
        3
    );
}

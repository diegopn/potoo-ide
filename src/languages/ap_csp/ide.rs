use crate::features::robot::{RobotFacing, RobotWorld};
use crate::languages::integration::{DEFAULT, Integration, WorkspaceTool};

fn sample_for_world(sample: &str, world: RobotWorld) -> String {
    let (row, column) = world.initial_position();
    let direction = match world.initial_facing() {
        RobotFacing::North => 0,
        RobotFacing::East => 1,
        RobotFacing::South => 2,
        RobotFacing::West => 3,
    };
    let (goal_row, goal_column) = world.goal();
    sample
        .replace(
            "// A grade começa na linha 5, coluna 1.",
            &format!(
                "// A grade começa na linha {}, coluna {}.",
                row + 1,
                column + 1
            ),
        )
        .replace("linha ← 5", &format!("linha ← {}", row + 1))
        .replace("coluna ← 1", &format!("coluna ← {}", column + 1))
        .replace("direcao ← 0", &format!("direcao ← {direction}"))
        .replace(
            "IF (linha = 1 AND coluna = 5)",
            &format!(
                "IF (linha = {} AND coluna = {})",
                goal_row + 1,
                goal_column + 1
            ),
        )
}

pub(crate) static INTEGRATION: Integration = Integration {
    contextual_sample: Some(sample_for_world),
    tool: WorkspaceTool::RobotSimulator,
    ..DEFAULT
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn starter_uses_configured_position_direction_and_goal() {
        let world = RobotWorld::new(3, 4, 2, 1, RobotFacing::East, &[(0, 3)]).unwrap();
        let sample = sample_for_world(super::super::examples::SAMPLE, world);
        assert!(sample.contains("linha ← 3"));
        assert!(sample.contains("coluna ← 2"));
        assert!(sample.contains("direcao ← 1"));
        assert!(sample.contains("IF (linha = 1 AND coluna = 3)"));
        let program = potoo_ap_csp_pseudocode_interpreter::parse(&sample).unwrap();
        potoo_ap_csp_pseudocode_interpreter::check(program).unwrap();
    }
}

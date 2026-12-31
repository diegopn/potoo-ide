#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RobotFacing {
    North,
    East,
    South,
    West,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RelativeDirection {
    Left,
    Right,
    Forward,
    Backward,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct RobotWorld {
    row: usize,
    column: usize,
    facing: RobotFacing,
    rows: usize,
    columns: usize,
    initial_row: usize,
    initial_column: usize,
    initial_facing: RobotFacing,
    obstacles: [u64; 7],
}

const GRID_SIZE: usize = 5;
pub(crate) const MAX_GRID_SIZE: usize = 20;

impl Default for RobotWorld {
    fn default() -> Self {
        Self::new(
            GRID_SIZE,
            GRID_SIZE,
            GRID_SIZE - 1,
            0,
            RobotFacing::North,
            &[(1, 2), (3, 3)],
        )
        .expect("default robot world is valid")
    }
}

impl RobotWorld {
    pub(crate) fn goal(self) -> (usize, usize) {
        for row in 0..self.rows {
            for column in (0..self.columns).rev() {
                if !self.is_obstacle(row, column) {
                    return (row, column);
                }
            }
        }
        (self.initial_row, self.initial_column)
    }

    pub(crate) fn configuration(self) -> String {
        let direction = match self.initial_facing {
            RobotFacing::North => 0,
            RobotFacing::East => 1,
            RobotFacing::South => 2,
            RobotFacing::West => 3,
        };
        let mut text = format!(
            "{},{},{},{},{}",
            self.rows, self.columns, self.initial_row, self.initial_column, direction
        );
        for row in 0..self.rows {
            for column in 0..self.columns {
                if self.is_obstacle(row, column) {
                    text.push_str(&format!(";{row},{column}"));
                }
            }
        }
        text
    }

    pub(crate) fn from_configuration(text: &str) -> Option<Self> {
        if text.len() > 4096 {
            return None;
        }
        let mut parts = text.split(';');
        let header: Vec<_> = parts
            .next()?
            .split(',')
            .map(str::parse::<usize>)
            .collect::<Result<_, _>>()
            .ok()?;
        let [rows, columns, row, column, direction] = header.as_slice() else {
            return None;
        };
        let facing = match direction {
            0 => RobotFacing::North,
            1 => RobotFacing::East,
            2 => RobotFacing::South,
            3 => RobotFacing::West,
            _ => return None,
        };
        let mut obstacles = Vec::new();
        for part in parts {
            let (row, column) = part.split_once(',')?;
            obstacles.push((row.parse().ok()?, column.parse().ok()?));
        }
        Self::new(*rows, *columns, *row, *column, facing, &obstacles).ok()
    }
    pub(crate) fn new(
        rows: usize,
        columns: usize,
        initial_row: usize,
        initial_column: usize,
        facing: RobotFacing,
        obstacles: &[(usize, usize)],
    ) -> Result<Self, &'static str> {
        if !(1..=MAX_GRID_SIZE).contains(&rows) || !(1..=MAX_GRID_SIZE).contains(&columns) {
            return Err("As dimensões devem estar entre 1 e 20.");
        }
        if initial_row >= rows || initial_column >= columns {
            return Err("A posição inicial está fora da grade.");
        }
        let mut world = Self {
            row: initial_row,
            column: initial_column,
            facing,
            rows,
            columns,
            initial_row,
            initial_column,
            initial_facing: facing,
            obstacles: [0; 7],
        };
        for &(row, column) in obstacles {
            if row >= rows || column >= columns {
                return Err("Um obstáculo está fora da grade.");
            }
            if (row, column) == (initial_row, initial_column) {
                return Err("A posição inicial contém um obstáculo.");
            }
            if world.is_obstacle(row, column) {
                return Err("Há obstáculos repetidos.");
            }
            let index = row * MAX_GRID_SIZE + column;
            world.obstacles[index / 64] |= 1 << (index % 64);
        }
        Ok(world)
    }

    pub(crate) fn reset(&mut self) {
        self.row = self.initial_row;
        self.column = self.initial_column;
        self.facing = self.initial_facing;
    }

    pub(crate) fn dimensions(self) -> (usize, usize) {
        (self.rows, self.columns)
    }

    pub(crate) fn initial_position(self) -> (usize, usize) {
        (self.initial_row, self.initial_column)
    }

    pub(crate) fn initial_facing(self) -> RobotFacing {
        self.initial_facing
    }

    pub(crate) fn row(self) -> usize {
        self.row
    }

    pub(crate) fn column(self) -> usize {
        self.column
    }

    pub(crate) fn facing(self) -> RobotFacing {
        self.facing
    }

    pub(crate) fn can_move(self, direction: RelativeDirection) -> bool {
        let facing = match direction {
            RelativeDirection::Forward => self.facing,
            RelativeDirection::Backward => turn_right(turn_right(self.facing)),
            RelativeDirection::Left => turn_left(self.facing),
            RelativeDirection::Right => turn_right(self.facing),
        };
        let (row_delta, column_delta) = match facing {
            RobotFacing::North => (-1, 0),
            RobotFacing::East => (0, 1),
            RobotFacing::South => (1, 0),
            RobotFacing::West => (0, -1),
        };
        let row = self.row as isize + row_delta;
        let column = self.column as isize + column_delta;
        row >= 0
            && column >= 0
            && row < self.rows as isize
            && column < self.columns as isize
            && !self.is_obstacle(row as usize, column as usize)
    }

    pub(crate) fn move_forward(&mut self) -> bool {
        if !self.can_move(RelativeDirection::Forward) {
            return false;
        }
        match self.facing {
            RobotFacing::North => self.row -= 1,
            RobotFacing::East => self.column += 1,
            RobotFacing::South => self.row += 1,
            RobotFacing::West => self.column -= 1,
        }
        true
    }

    pub(crate) fn rotate_left(&mut self) {
        self.facing = turn_left(self.facing);
    }

    pub(crate) fn rotate_right(&mut self) {
        self.facing = turn_right(self.facing);
    }

    pub(crate) fn is_obstacle(self, row: usize, column: usize) -> bool {
        if row >= self.rows || column >= self.columns {
            return false;
        }
        let index = row * MAX_GRID_SIZE + column;
        self.obstacles[index / 64] & (1 << (index % 64)) != 0
    }
}

fn turn_left(facing: RobotFacing) -> RobotFacing {
    match facing {
        RobotFacing::North => RobotFacing::West,
        RobotFacing::East => RobotFacing::North,
        RobotFacing::South => RobotFacing::East,
        RobotFacing::West => RobotFacing::South,
    }
}

fn turn_right(facing: RobotFacing) -> RobotFacing {
    match facing {
        RobotFacing::North => RobotFacing::East,
        RobotFacing::East => RobotFacing::South,
        RobotFacing::South => RobotFacing::West,
        RobotFacing::West => RobotFacing::North,
    }
}

#[cfg(test)]
mod tests {
    use super::{RelativeDirection, RobotFacing, RobotWorld};

    #[test]
    fn configuration_preserves_initial_state_and_rejects_invalid_data() {
        let initial = RobotWorld::new(3, 4, 2, 0, RobotFacing::East, &[(0, 3), (1, 2)]).unwrap();
        let mut moved = initial;
        assert!(moved.move_forward());
        moved.rotate_left();
        assert_eq!(
            RobotWorld::from_configuration(&moved.configuration()),
            Some(initial)
        );
        assert_eq!(initial.goal(), (0, 2));
        for invalid in [
            "",
            "0,4,0,0,0",
            "3,4,2,0,9",
            "3,4,2,0,0;2,0",
            "3,4,2,0,0;1,1;1,1",
        ] {
            assert_eq!(RobotWorld::from_configuration(invalid), None);
        }
    }

    #[test]
    fn starts_at_the_bottom_left_and_can_move_forward() {
        let world = RobotWorld::default();

        assert_eq!(world.row(), 4);
        assert_eq!(world.column(), 0);
        assert_eq!(world.facing(), RobotFacing::North);
        assert!(world.can_move(RelativeDirection::Forward));
    }

    #[test]
    fn blocks_grid_edges_and_obstacles() {
        let mut world = RobotWorld::default();
        world.rotate_left();

        assert!(!world.can_move(RelativeDirection::Forward));
        assert!(!world.can_move(RelativeDirection::Left));
        assert!(world.is_obstacle(1, 2));
        assert!(world.is_obstacle(3, 3));
    }

    #[test]
    fn moves_and_rotates_then_reset_restores_initial_state() {
        let mut world = RobotWorld::default();

        assert!(world.move_forward());
        assert_eq!(world.row(), 3);
        world.rotate_right();
        assert_eq!(world.facing(), RobotFacing::East);
        assert!(world.move_forward());
        assert_eq!((world.row(), world.column()), (3, 1));

        world.reset();

        assert_eq!((world.row(), world.column()), (4, 0));
        assert_eq!(world.facing(), RobotFacing::North);
    }

    #[test]
    fn validates_custom_world_configuration() {
        use RobotFacing::East;
        assert!(RobotWorld::new(0, 5, 0, 0, East, &[]).is_err());
        assert!(RobotWorld::new(5, 21, 0, 0, East, &[]).is_err());
        assert!(RobotWorld::new(2, 3, 2, 0, East, &[]).is_err());
        assert!(RobotWorld::new(2, 3, 0, 0, East, &[(0, 0)]).is_err());
        assert!(RobotWorld::new(2, 3, 0, 0, East, &[(2, 0)]).is_err());
        assert!(RobotWorld::new(2, 3, 0, 0, East, &[(1, 0), (1, 0)]).is_err());
    }

    #[test]
    fn custom_world_blocks_moves_and_resets_to_its_own_start() {
        let mut world = RobotWorld::new(2, 3, 1, 0, RobotFacing::East, &[(1, 2)]).unwrap();
        let initial = world;
        assert!(world.move_forward());
        assert!(!world.can_move(RelativeDirection::Forward));
        assert!(!world.move_forward());
        world.rotate_left();
        assert!(world.move_forward());
        assert!(!world.move_forward());
        world.reset();
        assert_eq!(world, initial);
        let edge = RobotWorld::new(20, 20, 0, 0, RobotFacing::North, &[(19, 19)]).unwrap();
        assert!(edge.is_obstacle(19, 19));
    }
}

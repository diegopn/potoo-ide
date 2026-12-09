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
}

const GRID_SIZE: usize = 5;
const OBSTACLES: [(usize, usize); 2] = [(1, 2), (3, 3)];

impl Default for RobotWorld {
    fn default() -> Self {
        Self {
            row: GRID_SIZE - 1,
            column: 0,
            facing: RobotFacing::North,
        }
    }
}

impl RobotWorld {
    pub(crate) fn reset(&mut self) {
        *self = Self::default();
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
            && row < GRID_SIZE as isize
            && column < GRID_SIZE as isize
            && !Self::is_obstacle(row as usize, column as usize)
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

    pub(crate) fn is_obstacle(row: usize, column: usize) -> bool {
        OBSTACLES.contains(&(row, column))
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
        assert!(RobotWorld::is_obstacle(1, 2));
        assert!(RobotWorld::is_obstacle(3, 3));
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
}

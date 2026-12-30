#include "Turns.h"
// The framework is `Motor`. A Mac finds it in any case.
#include <motor/Motor.h>

int turns(void) { return motor_speed() / 8; }

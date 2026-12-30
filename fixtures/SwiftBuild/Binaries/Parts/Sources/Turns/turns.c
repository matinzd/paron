#include "Turns.h"
// The names are `Motor` and `Availability.h`. A Mac finds them in any case.
#include <availability.h>
#include <motor/Motor.h>
#ifndef __IPHONE_15_0
#error "this is another header"
#endif

int turns(void) { return motor_speed() / 8; }

#import "Asker.h"
#import "Hello-Swift.h"

int ask_from_objective_c(void) {
    return (int)[[Answerer new] answer];
}

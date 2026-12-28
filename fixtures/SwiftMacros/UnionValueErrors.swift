// Each of these is wrong on purpose.
import AppIntents

@UnionValue enum Two { case both(String, Int) }
@UnionValue enum Without { case nothing }
@UnionValue enum Mixed { case text(String), nothing }
@UnionValue enum Empty {}
@UnionValue enum Same { case first(String), second(String) }
@UnionValue struct Structure {}
@UnionValue final class Object {}

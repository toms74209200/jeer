
class A {
  /// [BraceThenCharacter]: x{y
  int braceThenCharacter;

  /// [EscapeInAngles]: <x\)>
  int escapeInAngles;

  /// [EscapeThenBlankLine]: x\)
  ///
  int escapeThenBlankLine;

  /// [EscapeThenCharacter]: x\)y
  int escapeThenCharacter;

  /// [EscapeThenSpace]: x\) 
  int escapeThenSpace;

  /// [EscapeThenTag]: x\)
  /// @since y
  int escapeThenTag;
}

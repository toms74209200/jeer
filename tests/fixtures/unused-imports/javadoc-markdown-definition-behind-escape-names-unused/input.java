import a.BraceThenCharacter;
import a.EscapeInAngles;
import a.EscapeThenBlankLine;
import a.EscapeThenCharacter;
import a.EscapeThenSpace;
import a.EscapeThenTag;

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

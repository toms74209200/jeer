import java.util.List;

module a {
  requires transitive;
  requires static transitive.b;
}

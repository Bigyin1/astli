// Preserve the rows of a binary expression and align only trailing operators.
module multiline;
  assign y=a | b |
    c |
    d | e;
  assign result=first +
    adjustment -
    bias;
  assign valid=enabled &&
    (a ||
    longer ||
    c) &&
    ready;
  assign flags=a
    | bddd
    | c;
  assign bits=bus[W -
    1:0];

  always_comb begin
    if (a |
      bddd |
      c
    ) begin
      mask=a & // first
        data[idx] & // second
        b;
    end
    if (
      (select +
       delta -
       base) &&
      enabled &&
      ready
    ) state=Idle;

    product = x *
      scale /
      divisor;
    parity = data[0] ^
      control_bit ^
      carry;
    shifted = word <<
      amount <<
      extra;
  end
endmodule

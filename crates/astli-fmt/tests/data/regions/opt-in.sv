// Mentioning (* astli_fmt_regions *) does not opt in.
module plain;
  (* keep = "astli_fmt_regions" *) logic valid;
// pragma translate_off
  initial begin
    check();
  end
// pragma translate_on
  assign ready = valid;
//    assign ready = 0;
  assign done = valid;

  // > Counters
  logic [7:0] count;
  // Ordinary nested comment
    logic [7:0] backup;
endmodule

// The attribute on a later module cannot opt the file in.
(* astli_fmt_regions *)
module later;
  // Storage
    (* astli_fmt_regions *) logic storage;
  // Outputs
    logic value;
endmodule

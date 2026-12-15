// Tabs establish a region that mixes declarations and continuous assignments.
(* astli_fmt_regions *)
module switch_signals;
  //------- Switch signals
	logic enabled;
	assign enabled=select_i;
	logic active;
	assign active=enabled;
  //___________//
  assign status_o=active;
endmodule

// A continuous assignment can also be the first item of a nested fold.
module nested_routing;
	// Routing
		// AXI
			assign request = valid_i;
			logic request;
		assign pending = request;
	logic outside;
endmodule

// A marked declaration region ends before a continuous assignment.
module marked_declarations;
  // > Declarations
  logic first;
  assign first = select_i;
  logic second;
endmodule

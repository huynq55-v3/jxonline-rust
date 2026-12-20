-- 各门派接引弟子脚本　昆仑
-- By: Dan_Deng(2003-10-27)
-- Update: Dan_Deng(2004-05-25) 体服技能全开修改（调用外部文件方式）
Include("\\script\\task\\newtask\\newtask_head.lua")
Include("\\script\\task\\newtask\\education\\knowmagic.lua")
Include("\\script\\global\\skills_table.lua")
Include("\\script\\global\\map_helper.lua")
Include( "\\script\\missions\\freshman_match\\head.lua" )
npc_name = "Côn Lôn Hộ Pháp"

function default_talk()
	player_Faction = GetFaction()
	Uworld1000 = nt_getTask(1000)
	if (( Uworld1000 == 240 ) or ( Uworld1000 == 250 )) and ( GetLastFactionNumber() == 9 ) then
			nt_setTask(1000,250)
			Talk(1,"Uworld1000_jiaoyukunlun","Ngươi đã là đệ tử của bổn phái, không cần đi nữa, có thể trực tiếp gặp Long Ngũ nói chuyện.")
	elseif (player_Faction == "cuiyan") then
		Talk(1,"","Quả đúng là mỹ nữ! Người xứ Tây Bắc khổ hàn khó mà sánh được! ")
	elseif (player_Faction == "emei") then				
		Talk(1,"","Nữ lưu thì nên học cách chăm sóc chồng con! Vung gươm múa kiếm chẳng ra thể thống gì!  Đúng là thời thế đảo loạn! ")
	elseif (player_Faction == "tangmen") then
		Talk(1,"","Đường môn ám khí làm sao có thể so sánh với chú thuật đạo pháp thiên tôn của bọn ta! ")
	elseif (player_Faction == "wudu") then
		Talk(1,"","A! Tà ma ngoại đạo lại dám xuất hiện ở đây! Hãy xem thanh kiếm của lão gia đây! ")
	elseif (player_Faction == "tianwang") then
		Talk(1,"","Thiên vương bang tuy hiện nay khá mạnh, nhưng do một nữ lưu lãnh đạo!  Rồi cũng có ngày làm tiêu tan cơ nghiệp")
	elseif (player_Faction == "shaolin") then
		Talk(1,"","Ai cũng bảo Thiếu lâm là võ học chính tông nhưng sánh sao được với Thiên sư đạo thuật của Côn Lôn ta?")
	elseif (player_Faction == "wudang") then
		Talk(1,"","Hai phái chúng ta cùng thuộc đạo gia!  Việc gì cứ phải phân tranh cao thấp! ")
	elseif (player_Faction == "kunlun") then
		Say("Thế giới ngoài kia tươi đẹp chứ không như xứ Tây bắc khổ hàn này! Có muốn đi về không?",4,"Về thôi! Đa tạ đạo huynh! /return_yes","Tìm hiểu khu vực luyện công/map_help","Tìm hiểu võ nghệ bổn môn/skill_help","Chơi vui như thế này, về sớm làm gì?/no")
	elseif (player_Faction == "tianren") then
		Talk(1,"","Diệt sạch cẩu Kim chính là bổn phận cả đời ta!  Lại đây nếm thử một kiếm của lão gia nào! ")
	elseif (player_Faction == "gaibang") then
		Talk(1,"","Cái bang anh hùng!  Hừ!  Thực chất chỉ là một bọn ô hợp chả ra gì! ")
	elseif (nt_getTask(75) == 255) then		-- 学了野球拳的，不允许再入门派
		Talk(1,"","Tự học khổ luyện!  Tại hạ vô cùng bội phục! ")
	else						-- 只要不属于10个门派，不再单独检测“无门派”
		UTask_kl = nt_getTask(9)
--		if (GetSeries() == 4) and (GetCamp() == 4) and (GetLevel() >= 50) and (UTask_kl < 5*256) and (nt_getTask(5) == 70*256) then		-- 转门派任务启动
--			Say("昆仑护法：跟着道一老儿有什么好混的嘛，道一那老家伙四岁才会说话，七岁还尿裤子，你想你跟着他有什么前途！不如来我们昆仑派算了，象哥哥我这样仙风道骨，难道你不羡慕吗？",2,"嗯...可以考虑/defection_get","造谣诽谤，招摇撞骗之徒，我呸！/no")
		if ((UTask_kl > 5*256) and (UTask_kl < 10*256)) then		-- 入门任务中
			Talk(1,"","Bổn phái không nhận những kẻ lười biếng!  Trước tiên hãy hoàn thành nhiệm vụ nhập môn, sau hãy tính! ")
		elseif (UTask_kl >= 70*256) and (player_Faction ~= "kunlun") then					--已经出师
			Say("Nghe nói sau khi ngươi xuống núi đã lập chút công danh, có nhớ đến sư đệ sư muội chúng ta không?",3,"Tìm hiểu sở trường luyện công/map_help","Tìm hiểu võ nghệ bổn môn/skill_help","Kết thúc đối thoại/no")
		else
			Talk(1,"enroll_select","Côn Lôn phái ở Tây Vực xa xôi, rất ít giao hảo với Trung Nguyên. Trải qua mấy đời chưởng môn đã dần trở thành một trong Nhất đại môn phái. ")
		end
	end
end;

function defection_get()
	Talk(1,"","Ngươi mới là anh hùng thức thời!  Hãy mau đi nói với lão Đạo nhi, sau đó đến diện kiến chưởng môn Tuyền Cơ Tử của ta để xin nhập môn! ")
	nt_setTask(9,5*256+10)
	Msg2Player("Muốn gia nhập Côn Lôn phái, hãy đi xin phép Đạo Nhất Chân Nhân, sau đó đến diện kiến chưởng môn Tuyền Cơ Tử là được!")
	AddNote("Muốn gia nhập Côn Lôn phái, hãy đi xin phép Đạo Nhất Chân Nhân, sau đó đến diện kiến chưởng môn Tuyền Cơ Tử là được!")
end

function enroll_select()
	UTask_kl = nt_getTask(9)
	UTask_wd = nt_getTask(5)
	if ((UTask_wd > 5*256) and (UTask_wd < 10*256)) then		-- 已接了武当入门任务
		Talk(1,"","Thì ra ngươi vốn muốn gia nhập Võ Đang!  Cũng tốt thôi!  Nhân sĩ Trung nguyên thích sùng bái các danh môn chính phái")
	elseif (GetSeries() == 4) and (GetCamp() == 0) and (UTask_wd < 5*256) and (UTask_kl < 5*256) then		--水系、未入武当昆仑
		if (GetLevel() >= 10) then						--等级达到十级
			Say("Bổn môn tinh thông đạo chú kiếm thuật. Bọn Võ Đang  là cái thứ gì chứ!  Có muốn gia nhập bổn phái không?", 3, "Gia nhập Côn Lôn/go", "Để ta suy nghĩ kỹ lại xem/no","Tìm hiểu tinh hoa võ nghệ các môn phái/Uworld1000_knowmagic")
		else
			Talk(1,"","Căn bản của ngươi còn kém quá!  Hãy luyện đến cấp 10 đi rồi đến tìm ta! ")
		end
	end		-- 不是土系的就不再多说话了。
end;

function go()
	Uworld1000 = nt_getTask(1000)
	if ( Uworld1000 == 240 ) or ( Uworld1000 == 250 ) then
		nt_setTask(1000,260)
	end
	SetRevPos(131,57)		  				-- 等待提供重生点
	nt_setTask(9,10*256)						-- 直接入门
	SetFaction("kunlun")      			-- 玩家加入昆仑
	SetCamp(3)
	SetCurCamp(3)
	SetRank(19)
	nt_setTask(137,69)
	SetLastFactionNumber(9)
-- 直接处理流程
--	nt_setTask(9,80*256)
--	SetRank(75)
--	Msg2Player("欢迎你加入武当派，测试中直接学会本门所有技能。")
	add_kl(GetLevel())			-- 调用skills_table.lua中的函数，参数为学到多少级技能。
-- 结束
	Msg2Player("Hoan nghênh bạn gia nhập Côn Lôn phái. Trở thành Phất trần đệ tử! Học được Hô Phong Pháp, Cuồng Lôi Chấn Địa")
	AddNote("Gia nhập Côn Lôn phái, trở thành Phất Trần đệ tử.")
	Msg2Faction("kunlun",GetName().."từ hôm nay gia nhập Côn Lôn phái! Xin bái kiến các vị đạo huynh sư tỷ! Mong các vị quan tâm chỉ giáo!",GetName())
---off--	NewWorld(131, 1582, 3175)			-- 等待提供坐标

end;

function return_yes()
	NewWorld(131, 1582, 3175)			--把玩家传送到门派入口
end;

function kl_check_yes()			-- 按技能确定任务变量的检查。。。尚未相应更新
	if (GetSeries() ~= 2) then
		Talk(1,"","Ngũ hành của ngươi khác với bọn ta!  Đến đây làm gì? Hãy lên diễn đàn học hỏi thêm!")
	elseif (HaveMagic(91) >= 0) then		-- 做完了50级任务,佛光普照
		nt_setTask(1,60*256)
		Talk(1,"","Ta đã phục hồi lại trạng thái nhiệm vụ của ngươi! Bây giờ ngươi có thể đi nhận nhiệm vụ xuất sư ")
	elseif (HaveMagic(88) >= 0) then		-- 做完了40级任务,不灭不绝
		nt_setTask(1,50*256)
		Talk(1,"","Ta đã chỉnh lý lại trạng thái nhiệm vụ của ngươi. Ngươi đã hoàn thành nhiệm vụ cấp 40.")
	elseif (HaveMagic(85) >= 0) then		-- 做完了30级任务,一叶知秋
		nt_setTask(1,40*256)
		Talk(1,"","Ta đã chỉnh lý lại trạng thái nhiệm vụ của ngươi. Ngươi đã hoàn thành nhiệm vụ cấp 30.")
	elseif (HaveMagic(82) >= 0) then		-- 做完了20级任务,四象同归
		nt_setTask(1,30*256)
		Talk(1,"","Ta đã chỉnh lý lại trạng thái nhiệm vụ của ngươi. Ngươi đã hoàn thành nhiệm vụ cấp 20.")
	elseif (HaveMagic(77) >= 0) then		-- 做完了10级任务,峨眉剑法
		nt_setTask(1,20*256)
		Talk(1,"","Ta đã chỉnh lý lại trạng thái nhiệm vụ của ngươi. Ngươi đã hoàn thành nhiệm vụ cấp 10.")
	else
		nt_setTask(1,10*256)
		Talk(1,"","Ta đã chỉnh lý lại trạng thái nhiệm vụ của ngươi. Ngươi đã có thể nhận nhiệm vụ cấp 10.")
	end
end;

function em_check_no()
	Say("Thế giới ngoài kia tươi đẹp chứ không như xứ Tây bắc khổ hàn này! Có muốn đi về không?",2,"Về thôi! Đa tạ đạo huynh! /return_yes","Chơi vui như thế này, về sớm làm gì?/no")
end

function Uworld1000_jiaoyukunlun()
	nt_setTask(1000,260)
	Msg2Player("Đệ tử tiếp dẫn Côn Lôn phái bảo bạn không cần đi nữa, có thể trực tiếp gặp Long Ngũ nói chuyện")
end

function no()
end;
